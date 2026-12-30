use super::{clear, deferred, geometry_group, pipeline_set::Layouts, VoxelRenderer};
use crate::pipeline::Output;
use std::sync::{Once, OnceLock};
use wgpu::*;

mod parts;
pub(super) use parts::Parts;

pub(super) const CACHE_BINDING: u32 = 18;
pub(super) const FRAME_BINDING: u32 = 19;
const BYTES_PER_PIXEL: u64 = 16;
// 编号在缓存中占 9 位。归零前清空，周期取 9 的倍数保持分块相位连续。
const LAST_FRAME: u32 = 504;

pub(super) fn enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var("MW_PATH_REUSE").as_deref() == Ok("1"))
}

const STUB: &str = include_str!("shaders/top/path_off.wgsl");
const EXPERIMENT: &str = include_str!("shaders/top/path_reuse.wgsl");

fn shader_source(source: &str, compile: impl FnOnce(&str) -> String) -> Option<String> {
    // 在后端转换换行和功能标记前替换，与着色器包拼接时使用同一份源码。
    let (before, after) = source.split_once(STUB)?;
    let mut source = format!("{before}{EXPERIMENT}{after}");
    // 只有实验变体记录已走过的区块状态与原始交点。共用原来的寻路和照明。
    for (line, record) in [
        (
            "let known = all(grid_slots[slot].chunk == chunk);",
            "if path_record && (!known || grid_slots[slot].mask.w == 0u) { path_unready = true; }",
        ),
        (
            "let block = met.end == MET_BLOCK && !met.unsure;",
            "path_check_met(met, there);",
        ),
        (
            "let one = trace_grid(start, ray, wide, seen);",
            "path_capture(one, i, most);",
        ),
        (
            "var code = u32(shown.a * 255. + 0.5);",
            "path_material = mat; path_shape = shape.xy; path_mode = code;",
        ),
    ] {
        if source.matches(line).count() != 1 {
            return None;
        }
        source = source.replace(line, &format!("{line}\n    {record}"));
    }
    // 片元写存储后驱动可能做晚深度测试。背景在完整打光之前退出。
    let depth = "sun_pixel = at.xy;";
    if source.matches(depth).count() != 1 {
        return None;
    }
    source = source.replace(
        depth,
        "sun_pixel = at.xy;\n    if textureLoad(depth_map, vec2<i32>(at.xy), 0) >= 1. { discard; }",
    );
    Some(compile(&source))
}

pub(super) struct Lighting {
    pub geometry: BindGroupLayout,
    pub pipeline: RenderPipeline,
}

impl Lighting {
    pub fn new(device: &Device, layouts: &Layouts, source: &str, output: Output) -> Option<Self> {
        if !enabled() || output.samples != 1 || output.format != TextureFormat::Rgba16Float {
            return None;
        }
        let Some(source) = shader_source(source, |source| clear::pipelines::source(device, source))
        else {
            eprintln!("找不到反射路径着色器入口，改用完整追踪");
            return None;
        };
        let result = crate::guarded(device, || {
            let geometry = geometry_group::layout(device, layouts.reflection_depth.is_some(), true);
            let layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
                label: Some("reflection path lighting"),
                bind_group_layouts: &[
                    Some(&layouts.globals),
                    Some(&geometry),
                    Some(&layouts.lamps.maps),
                    Some(&layouts.shadow),
                ],
                immediate_size: 0,
            });
            let module = device.create_shader_module(ShaderModuleDescriptor {
                label: Some("reflection path lighting"),
                source: ShaderSource::Wgsl(source.into()),
            });
            let pipeline = deferred::light_pipeline(device, &module, &layout, output);
            Self { geometry, pipeline }
        });
        match result {
            Ok(paths) => Some(paths),
            Err(reason) => {
                eprintln!("反射路径复用管线回退：{reason}");
                None
            }
        }
    }
}

struct Cache {
    size: [u32; 2],
    pixels: Buffer,
    frame: Buffer,
}

impl Cache {
    fn new(device: &Device, size: [u32; 2], bytes: u64) -> Self {
        let make = |label, size, usage| {
            device.create_buffer(&BufferDescriptor {
                label: Some(label),
                size,
                usage: usage | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        Self {
            size,
            pixels: make("reflection path cache", bytes, BufferUsages::STORAGE),
            frame: make("reflection path frame", 16, BufferUsages::UNIFORM),
        }
    }
}

#[derive(Default)]
pub(super) struct Frames {
    cache: Option<Cache>,
    number: u32,
    failed_size: Option<[u32; 2]>,
}

impl Frames {
    pub fn buffers(&self, encoder: &mut CommandEncoder) -> Option<[&Buffer; 2]> {
        let cache = self.cache.as_ref().filter(|_| self.number != 0)?;
        if self.number == 1 {
            encoder.clear_buffer(&cache.pixels, 0, None);
        }
        Some([&cache.pixels, &cache.frame])
    }
}

impl VoxelRenderer {
    /// 只接同尺寸、连续且完全静止的主视图。失效后清空缓存，再用当前帧完整追踪。
    pub(crate) fn prepare_path_frames(
        &mut self,
        device: &Device,
        size: [u32; 2],
        (legacy, eligible): (bool, bool),
    ) -> bool {
        let frames = &mut self.path_frames;
        if !eligible {
            if frames.number != 0 {
                static FALLBACK: Once = Once::new();
                FALLBACK.call_once(|| eprintln!("反射路径静止条件变化，恢复完整追踪"));
            }
            frames.number = 0;
            return legacy;
        }
        if frames.cache.as_ref().is_none_or(|cache| cache.size != size) {
            frames.number = 0;
            if frames.failed_size == Some(size) {
                return legacy;
            }
            let bytes = u64::from(size[0])
                .checked_mul(u64::from(size[1]))
                .and_then(|pixels| pixels.checked_mul(BYTES_PER_PIXEL));
            let limits = device.limits();
            let max = limits
                .max_buffer_size
                .min(limits.max_storage_buffer_binding_size.into());
            let created = bytes
                .filter(|&bytes| bytes > 0 && bytes <= max)
                .ok_or_else(|| "缓存超过设备缓冲大小限制".to_string())
                .and_then(|bytes| crate::guarded(device, || Cache::new(device, size, bytes)));
            match created {
                Ok(cache) => frames.cache = Some(cache),
                Err(reason) => {
                    frames.failed_size = Some(size);
                    eprintln!("反射路径缓存回退：{reason}");
                    return legacy;
                }
            }
        }
        let cache = frames.cache.as_ref().expect("path cache prepared");
        frames.number = frames.number % LAST_FRAME + 1;
        let key = [frames.number, size[0], 0, 0];
        self.queue
            .write_buffer(&cache.frame, 0, bytemuck::cast_slice(&key));
        if frames.number == 2 {
            static ACTIVE: Once = Once::new();
            ACTIVE.call_once(|| eprintln!("静止画面已启用反射路径缓存"));
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voxel::pack::ShaderPack;

    #[test]
    fn path_pack_survives_the_desktop_shader_source_conversion() {
        let pack = ShaderPack::builtin_top();
        for dual in [false, true] {
            for depth in [false, true] {
                let source = shader_source(&pack.source, |source| {
                    clear::pipelines::prepare_source(source, dual, depth)
                })
                .expect("内置着色器含路径占位");
                assert_eq!(source.matches("struct PathLobe").count(), 1);
                assert!(source.contains("var<storage, read_write> path_cache"));
                crate::shader_check::validate(&source).unwrap();
            }
        }
    }
}
