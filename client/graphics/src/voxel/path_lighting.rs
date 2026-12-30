use super::{VoxelRenderer, clear, deferred, geometry_group, pipeline_set::Layouts};

mod parts;
use crate::pipeline::Output;
pub(super) use parts::Parts;
use std::sync::{Once, OnceLock};
use wgpu::*;

pub(super) const BINDINGS: [u32; 2] = [18, 19];
pub(super) const PARTS_BINDING: u32 = 20;
const FORMATS: [TextureFormat; 2] = [TextureFormat::Rgba32Uint, TextureFormat::Rgba16Uint];

pub(super) fn enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var("MW_PATH_REUSE").as_deref() == Ok("1"))
}

const STUB: &str = include_str!("shaders/top/path_off.wgsl");
const EXPERIMENT: &str = include_str!("shaders/top/path_reuse.wgsl");

fn shader_source(source: &str, compile: impl FnOnce(&str) -> String) -> Option<String> {
    // 在后端转换换行和功能标记前替换，与着色器包拼接时使用同一份源码。
    let (before, after) = source.split_once(STUB)?;
    Some(compile(&format!("{before}{EXPERIMENT}{after}")))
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
        let limits = device.limits();
        let reflection_depth = layouts.reflection_depth.is_some();
        // 普通打光占 19 张片元贴图，深度层占一张，相邻帧的路径占两张。
        let sampled = 21 + u32::from(reflection_depth);
        // 线性场景颜色 8 字节，两张历史输出各 16 和 8 字节。
        if limits.max_sampled_textures_per_shader_stage < sampled
            || limits.max_color_attachments < 3
            || limits.max_color_attachment_bytes_per_sample < 32
        {
            static LIMITED: Once = Once::new();
            LIMITED.call_once(|| eprintln!("设备绑定或颜色附件容量不足，反射路径改用完整追踪"));
            return None;
        }
        let Some(source) = shader_source(source, |source| clear::pipelines::source(device, source))
        else {
            eprintln!("找不到反射路径着色器入口，改用完整追踪");
            return None;
        };
        let result = crate::guarded(device, || {
            let geometry = geometry_group::layout(device, reflection_depth, true);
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
            let targets = [output.format, FORMATS[0], FORMATS[1]].map(|f| Some(f.into()));
            let pipeline =
                deferred::light_pipeline_for(device, &module, &layout, ("path_light_fs", &targets));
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

struct Images {
    size: [u32; 2],
    pairs: [[TextureView; 2]; 2],
    empty: [TextureView; 2],
    blockers: Buffer,
    blockers_revision: Option<u64>,
}

impl Images {
    fn new(device: &Device, size: [u32; 2]) -> Self {
        let make = |[width, height]: [u32; 2], usage: TextureUsages| {
            FORMATS.map(|format| {
                device
                    .create_texture(&TextureDescriptor {
                        label: Some("reflection path history"),
                        size: Extent3d {
                            width,
                            height,
                            depth_or_array_layers: 1,
                        },
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: TextureDimension::D2,
                        format,
                        usage,
                        view_formats: &[],
                    })
                    .create_view(&Default::default())
            })
        };
        let sampled = TextureUsages::TEXTURE_BINDING;
        Self {
            size,
            pairs: [(); 2].map(|()| make(size, sampled | TextureUsages::RENDER_ATTACHMENT)),
            empty: make([1, 1], sampled),
            blockers: device.create_buffer(&BufferDescriptor {
                label: Some("reflection part bounds"),
                size: parts::BYTES,
                usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            blockers_revision: None,
        }
    }
}

#[derive(Default)]
pub(super) struct Frames {
    images: Option<Images>,
    current: Option<usize>,
    load_previous: bool,
    failed_size: Option<[u32; 2]>,
}

impl Frames {
    pub fn views(&self) -> Option<((&[TextureView; 2], &Buffer), &[TextureView; 2])> {
        let images = self.images.as_ref()?;
        let current = self.current?;
        let before = if self.load_previous {
            &images.pairs[1 - current]
        } else {
            &images.empty
        };
        Some(((before, &images.blockers), &images.pairs[current]))
    }
}

impl VoxelRenderer {
    /// 只接同尺寸、连续且完全静止的主视图。切断后第一帧只写初始候选。
    pub(crate) fn prepare_path_frames(
        &mut self,
        device: &Device,
        size: [u32; 2],
        (legacy, eligible): (bool, bool),
    ) -> bool {
        let frames = &mut self.path_frames;
        if !eligible {
            frames.current = None;
            frames.load_previous = false;
            return legacy;
        }
        if !frames.images.as_ref().is_some_and(|i| i.size == size) {
            if frames.failed_size == Some(size) {
                return legacy;
            }
            frames.current = None;
            frames.images = None;
            match crate::guarded(device, || Images::new(device, size)) {
                Ok(images) => frames.images = Some(images),
                Err(reason) => {
                    frames.failed_size = Some(size);
                    eprintln!("反射路径历史贴图回退：{reason}");
                    return legacy;
                }
            }
        }
        let images = frames.images.as_mut().expect("history images prepared");
        let parts = &self.parts.paths;
        if images.blockers_revision != Some(parts.revision) {
            let Some(words) = parts.words() else {
                frames.current = None;
                frames.load_previous = false;
                return legacy;
            };
            self.queue
                .write_buffer(&images.blockers, 0, bytemuck::cast_slice(words));
            images.blockers_revision = Some(parts.revision);
        }
        frames.load_previous = frames.current.is_some();
        frames.current = Some(frames.current.map_or(0, |previous| 1 - previous));
        if frames.load_previous {
            static ACTIVE: Once = Once::new();
            ACTIVE.call_once(|| eprintln!("静止画面已启用反射路径复用"));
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
                assert!(source.contains("fn path_light_fs("));
                crate::shader_check::validate(&source).unwrap();
            }
        }
    }
}
