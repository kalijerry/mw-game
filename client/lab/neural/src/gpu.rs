//! 管线与缓冲。尺寸一变整套重建，历史随之清空。

use wgpu::util::{BufferInitDescriptor, DeviceExt};
use wgpu::*;

/// 走动时回查的帧数，含本帧。
pub(crate) const HISTORY: u32 = 12;

/// 帧参数里每个历史帧的一项。
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct Pose {
    /// 抖动 x、y，槽位，这一帧是否在走动。
    pub a: [f32; 4],
    /// 重投影矩阵末行。
    pub z: [f32; 4],
    /// 近、远裁剪面。
    pub p: [f32; 4],
}

/// 布局与 `common.wgsl` 的 `Frame` 一致。
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct Params {
    pub size: [u32; 4],
    pub info: [u32; 4],
    pub flags: [u32; 4],
    pub target: [u32; 4],
    pub pose: [Pose; HISTORY as usize],
}

/// 一步计算。
pub(crate) struct Pipelines {
    pub expose: ComputePipeline,
    pub convert: ComputePipeline,
    pub still: ComputePipeline,
    pub moving: ComputePipeline,
    pub layer1: ComputePipeline,
    pub layer2: ComputePipeline,
    pub compose: ComputePipeline,
}

/// 各着色器的全文，供校验。
pub(crate) fn sources() -> [(&'static str, String); 5] {
    let common = include_str!("shaders/common.wgsl");
    let join = |body: &str| format!("{common}{body}");
    [
        ("convert", join(include_str!("shaders/convert.wgsl"))),
        ("still", join(include_str!("shaders/still.wgsl"))),
        ("moving", join(include_str!("shaders/moving.wgsl"))),
        ("net", join(include_str!("shaders/net.wgsl"))),
        ("compose", join(include_str!("shaders/compose.wgsl"))),
    ]
}

impl Pipelines {
    pub fn new(device: &Device) -> Self {
        let [convert, still, moving, net, compose] = sources().map(|(label, source)| {
            device.create_shader_module(ShaderModuleDescriptor {
                label: Some(label),
                source: ShaderSource::Wgsl(source.into()),
            })
        });
        let make = |module: &ShaderModule, entry: &str| {
            device.create_compute_pipeline(&ComputePipelineDescriptor {
                label: Some(entry),
                layout: None,
                module,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        Self {
            expose: make(&convert, "expose"),
            convert: make(&convert, "convert"),
            still: make(&still, "main"),
            moving: make(&moving, "main"),
            layer1: make(&net, "layer1"),
            layer2: make(&net, "layer2"),
            compose: make(&compose, "main"),
        }
    }
}

/// 随尺寸分配的缓冲。
pub(crate) struct Buffers {
    pub render: [u32; 2],
    pub display: [u32; 2],
    /// 输出网格：输入的两倍。
    pub grid: [u32; 2],
    pub history: Buffer,
    pub exposure: Buffer,
    pub states: Buffer,
    pub features: Buffer,
    pub first: Buffer,
    pub mid: Buffer,
    /// 上一帧输出与本帧输出，逐帧对调。
    pub outputs: [Buffer; 2],
    /// 预热、正常两份帧参数。
    pub params: [Buffer; 2],
}

impl Buffers {
    pub fn new(device: &Device, render: [u32; 2], display: [u32; 2]) -> Result<Self, String> {
        let grid = render.map(|v| v * 2);
        // 网络只会放大两倍；窗口边长为奇数时差一个像素。
        if grid.iter().zip(display).any(|(g, d)| g.abs_diff(d) > 1) {
            return Err(format!(
                "A模型只支持 50% 渲染比例，现在是 {}×{} 到 {}×{}",
                render[0], render[1], display[0], display[1]
            ));
        }
        let low = u64::from(render[0]) * u64::from(render[1]);
        let high = u64::from(grid[0]) * u64::from(grid[1]);
        let limit = device
            .limits()
            .max_storage_buffer_binding_size
            .min(device.limits().max_buffer_size);
        let largest = (low * 16 * u64::from(HISTORY)).max(high * 48);
        if largest > limit {
            return Err(format!(
                "这张显卡单个缓冲最多 {} MB，A模型在这个分辨率要 {} MB",
                limit >> 20,
                largest >> 20
            ));
        }
        let make = |label, size| {
            device.create_buffer(&BufferDescriptor {
                label: Some(label),
                size,
                usage: BufferUsages::STORAGE,
                mapped_at_creation: false,
            })
        };
        let params = || {
            device.create_buffer_init(&BufferInitDescriptor {
                label: Some("neural frame"),
                contents: bytemuck::bytes_of(&Params::default()),
                usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            })
        };
        Ok(Self {
            render,
            display,
            grid,
            history: make("neural history", low * 16 * u64::from(HISTORY)),
            exposure: make("neural exposure", u64::from(HISTORY) * 4),
            states: make("neural still", high * 48),
            features: make("neural features", high * 48),
            first: make("neural layer", high * 32),
            mid: make("neural mid", high * 24),
            outputs: [
                make("neural out a", high * 16),
                make("neural out b", high * 16),
            ],
            params: [params(), params()],
        })
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_shader_parses() {
        let sources = super::sources();
        for (label, source) in &sources {
            mw_graphics::shader_check::validate(source).unwrap_or_else(|e| panic!("{label}: {e}"));
        }
        let texts: Vec<String> = sources.into_iter().map(|s| s.1).collect();
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/shaders");
        // 公共段单独不成文件，其余每个都要在清单里。
        let missing = mw_graphics::shader_check::unlisted(&dir, &texts).unwrap();
        assert!(missing.is_empty(), "{missing:?}");
    }
}
