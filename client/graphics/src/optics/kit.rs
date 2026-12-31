//! 各步共用的小工具：贴图、管线、绑定、整屏通道和这一帧的参数。
use wgpu::*;

/// 亮点和叠加光的格式。
pub(super) const HDR: TextureFormat = TextureFormat::Rgba16Float;
/// 单通道：可见比例、污渍遮罩。
pub(super) const MONO: TextureFormat = TextureFormat::R16Float;

const COMMON: &str = include_str!("common.wgsl");
pub(super) const VISIBILITY: &str = include_str!("visibility.wgsl");
pub(super) const PYRAMID: &str = include_str!("pyramid.wgsl");
pub(super) const SKY: &str = include_str!("sky.wgsl");
pub(super) const SPREAD: &str = include_str!("spread.wgsl");
pub(super) const DIRT: &str = include_str!("dirt.wgsl");
pub(super) const STAR: &str = include_str!("star.wgsl");
pub(super) const POINT: &str = include_str!("point.wgsl");

fn source(body: &str) -> String {
    format!("{COMMON}\n{body}")
}

/// 交给显卡的每一份源码，离线校验用。
#[cfg(test)]
pub(crate) fn shader_sources() -> Vec<(String, String)> {
    let all = [
        ("visibility", VISIBILITY),
        ("pyramid", PYRAMID),
        ("sky", SKY),
        ("spread", SPREAD),
        ("dirt", DIRT),
        ("star", STAR),
        ("point", POINT),
    ];
    all.map(|(name, body)| (format!("optics/{name}"), source(body)))
        .into()
}

pub(super) fn module(device: &Device, body: &str) -> ShaderModule {
    device.create_shader_module(ShaderModuleDescriptor {
        label: Some("optics"),
        source: ShaderSource::Wgsl(source(body).into()),
    })
}

/// 颜色怎么写进目标。
#[derive(Clone, Copy)]
pub(super) enum Mix {
    Replace,
    Add,
    /// 按输出的 a 和原有内容混合。
    Over,
}

pub(super) fn pipeline(
    device: &Device,
    module: &ShaderModule,
    (vs, fs): (&str, &str),
    format: TextureFormat,
    mix: Mix,
) -> RenderPipeline {
    let both = |src_factor, dst_factor| {
        let part = BlendComponent {
            src_factor,
            dst_factor,
            operation: BlendOperation::Add,
        };
        BlendState {
            color: part,
            alpha: part,
        }
    };
    let blend = match mix {
        Mix::Replace => None,
        Mix::Add => Some(both(BlendFactor::One, BlendFactor::One)),
        Mix::Over => Some(both(BlendFactor::SrcAlpha, BlendFactor::OneMinusSrcAlpha)),
    };
    device.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some(fs),
        layout: None,
        vertex: VertexState {
            module,
            entry_point: Some(vs),
            buffers: &[],
            compilation_options: Default::default(),
        },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(FragmentState {
            module,
            entry_point: Some(fs),
            targets: &[Some(ColorTargetState {
                format,
                blend,
                write_mask: ColorWrites::ALL,
            })],
            compilation_options: Default::default(),
        }),
        cache: None,
        multiview_mask: None,
    })
}

/// 只给管线实际用到的绑定。
pub(super) fn bind(
    device: &Device,
    pipeline: &RenderPipeline,
    entries: &[(u32, BindingResource<'_>)],
) -> BindGroup {
    let entries: Vec<_> = entries
        .iter()
        .map(|(binding, resource)| BindGroupEntry {
            binding: *binding,
            resource: resource.clone(),
        })
        .collect();
    device.create_bind_group(&BindGroupDescriptor {
        label: Some("optics"),
        layout: &pipeline.get_bind_group_layout(0),
        entries: &entries,
    })
}

pub(super) fn pass<'a>(
    encoder: &'a mut CommandEncoder,
    view: &TextureView,
    load: LoadOp<Color>,
) -> RenderPass<'a> {
    encoder.begin_render_pass(&RenderPassDescriptor {
        label: Some("optics"),
        color_attachments: &[Some(RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: Operations {
                load,
                store: StoreOp::Store,
            },
        })],
        ..Default::default()
    })
}

/// 画一个整屏三角形。
pub(super) fn draw(
    encoder: &mut CommandEncoder,
    view: &TextureView,
    load: LoadOp<Color>,
    pipeline: &RenderPipeline,
    group: &BindGroup,
) {
    let mut pass = pass(encoder, view, load);
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, group, &[]);
    pass.draw(0..3, 0..1);
}

pub(super) const CLEAR: LoadOp<Color> = LoadOp::Clear(Color::TRANSPARENT);

pub(super) fn texture(
    device: &Device,
    size: [u32; 2],
    mips: u32,
    format: TextureFormat,
) -> Texture {
    device.create_texture(&TextureDescriptor {
        label: Some("optics"),
        size: Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        },
        mip_level_count: mips,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format,
        usage: TextureUsages::TEXTURE_BINDING
            | TextureUsages::RENDER_ATTACHMENT
            | TextureUsages::COPY_SRC
            | TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

pub(super) fn view(texture: &Texture) -> TextureView {
    texture.create_view(&Default::default())
}

/// 每一级单独的视图。
pub(super) fn levels(texture: &Texture) -> Vec<TextureView> {
    (0..texture.mip_level_count())
        .map(|level| {
            texture.create_view(&TextureViewDescriptor {
                base_mip_level: level,
                mip_level_count: Some(1),
                ..Default::default()
            })
        })
        .collect()
}

/// 金字塔级数：最粗一级大约剩 `coarsest` 行。随分辨率定，模糊占画面的比例才一致。
pub(super) fn level_count(size: [u32; 2], coarsest: u32) -> u32 {
    let wanted = (size[1] / coarsest).max(1).ilog2() + 1;
    wanted.clamp(2, size[0].max(size[1]).ilog2() + 1)
}

pub(super) fn shrink(size: [u32; 2], by: u32) -> [u32; 2] {
    size.map(|v| v.div_ceil(by).max(1))
}

pub(super) fn params(device: &Device, value: [f32; 4]) -> Buffer {
    let buffer = device.create_buffer(&BufferDescriptor {
        label: Some("optics params"),
        size: 16,
        usage: BufferUsages::UNIFORM,
        mapped_at_creation: true,
    });
    buffer
        .slice(..)
        .get_mapped_range_mut()
        .copy_from_slice(bytemuck::cast_slice(&value));
    buffer.unmap();
    buffer
}

pub(super) fn sampler(device: &Device) -> Sampler {
    device.create_sampler(&SamplerDescriptor {
        mag_filter: FilterMode::Linear,
        min_filter: FilterMode::Linear,
        mipmap_filter: MipmapFilterMode::Linear,
        ..Default::default()
    })
}
