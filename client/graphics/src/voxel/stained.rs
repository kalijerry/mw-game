//! 阳光透过玻璃和冰以后剩下的颜色：从太阳方向画的一张图，和近处阴影图同一个投影、一起重画，画好抄进缓冲给打光读。
//! 会转动、移动的结构上的玻璃还不染色，只投边框的影子。
//! 着色器在 `shaders/top/stained.wgsl`。附近没有这些方块时不建图，绑一小段空缓冲。
use super::clear::media;
use super::pipeline_set::VERTICES;
use super::shadow::Shadow;
use super::spaces::PLACE_BINDING;
use super::VoxelRenderer;
use bytemuck::bytes_of;
use wgpu::*;
mod ready_stained;

/// 边长，近处阴影图的一半：染色的边缘本来就有边框的影子压着。着色器里写着同一个数，`room.rs` 按它留显存。
const EDGE: u32 = 1024;
/// 画两张：一张 rgb 是留下几成光、a 是最近一层的深度；一张 r 是最远一层的深度、a 是层数。
const FORMAT: TextureFormat = TextureFormat::Rgba16Float;
/// 一个像素几字节。
const TEXEL: u32 = 8;
const MAPS: u32 = 2;
/// 不动的东西的阴影图，着色器里同号。
const STILL_BINDING: u32 = 14;
/// 与 `clear_marks.wgsl` 的 `media` 同号。
const MEDIA_BINDING: u32 = 13;

/// 没有玻璃的地方：光全留下、最近的深度在最远处；没有一层。
const OPEN: [Color; MAPS as usize] = [Color::WHITE, Color::TRANSPARENT];

#[derive(Clone)]
pub(super) struct Layout {
    group: BindGroupLayout,
    pub pipeline: PipelineLayout,
}

impl Layout {
    /// `surfaced` 是带材质图的第 1 组，靠它认出介质。
    pub fn new(device: &Device, globals: &BindGroupLayout, surfaced: &BindGroupLayout) -> Self {
        let entry = |binding, visibility, ty| BindGroupLayoutEntry {
            binding,
            visibility,
            ty: BindingType::Buffer {
                ty,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let uniform = BufferBindingType::Uniform;
        let both = ShaderStages::VERTEX_FRAGMENT;
        let group = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("stained light"),
            entries: &[
                entry(
                    0,
                    ShaderStages::VERTEX,
                    BufferBindingType::Storage { read_only: true },
                ),
                entry(PLACE_BINDING, both, uniform),
                entry(MEDIA_BINDING, both, uniform),
                BindGroupLayoutEntry {
                    binding: STILL_BINDING,
                    visibility: ShaderStages::FRAGMENT,
                    ty: BindingType::Texture {
                        sample_type: TextureSampleType::Depth,
                        view_dimension: TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let pipeline = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("stained light"),
            bind_group_layouts: &[Some(globals), Some(surfaced), Some(&group)],
            immediate_size: 0,
        });
        Self { group, pipeline }
    }
}

/// 几层玻璃的颜色相乘，深度取最近和最远的，层数相加，先画谁都一样。
pub(super) fn pipeline(
    device: &Device,
    module: &ShaderModule,
    layout: &PipelineLayout,
) -> RenderPipeline {
    let part = |src_factor, dst_factor, operation| BlendComponent {
        src_factor,
        dst_factor,
        operation,
    };
    let (one, zero) = (BlendFactor::One, BlendFactor::Zero);
    let targets = [
        BlendState {
            color: part(BlendFactor::Dst, zero, BlendOperation::Add),
            alpha: part(one, one, BlendOperation::Min),
        },
        BlendState {
            color: part(one, one, BlendOperation::Max),
            alpha: part(one, one, BlendOperation::Add),
        },
    ]
    .map(|blend| {
        Some(ColorTargetState {
            format: FORMAT,
            blend: Some(blend),
            write_mask: ColorWrites::ALL,
        })
    });
    device.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some("stained light"),
        layout: Some(layout),
        vertex: VertexState {
            module,
            entry_point: Some("stained_vs"),
            buffers: &[VERTICES],
            compilation_options: Default::default(),
        },
        // 每块只算朝着太阳的那一面。
        primitive: PrimitiveState {
            cull_mode: Some(Face::Back),
            ..Default::default()
        },
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(FragmentState {
            module,
            entry_point: Some("stained_fs"),
            targets: &targets,
            compilation_options: Default::default(),
        }),
        cache: None,
        multiview_mask: None,
    })
}

pub(super) struct Stained {
    /// 打光时读的那份。
    pub shown: Buffer,
    table: Buffer,
    /// 太阳看到的颜色，和画它时的第 2 组；范围里有过玻璃才有。
    drawn: Option<([Texture; MAPS as usize], BindGroup)>,
}

impl Stained {
    pub fn new(device: &Device) -> Self {
        Self {
            shown: storage(device, 1),
            table: device.create_buffer(&BufferDescriptor {
                label: Some("stained media"),
                size: std::mem::size_of::<media::Table>() as u64,
                usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            drawn: None,
        }
    }
}

fn storage(device: &Device, texels: u32) -> Buffer {
    device.create_buffer(&BufferDescriptor {
        label: Some("stained light"),
        size: u64::from(texels * TEXEL * MAPS),
        usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn map(device: &Device) -> Texture {
    device.create_texture(&TextureDescriptor {
        label: Some("stained light"),
        size: Extent3d {
            width: EDGE,
            height: EDGE,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: FORMAT,
        usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
        view_formats: &[],
    })
}
