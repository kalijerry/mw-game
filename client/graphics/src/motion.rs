//! 像素运动通道：写运动贴图和反应遮罩。着色器自带，不要求着色器包配合。
use crate::geometry::{INSTANCE, MESH};
use crate::pipeline::DEPTH;
use crate::targets::{TemporalImages, MOTION, REACTIVE};
use crate::view::Reprojection;
use crate::voxel::creatures::{CREATURES, CREATURES_WAS, JOINTS};
use crate::voxel::parts::{INSTANCES, INSTANCES_WAS};
use crate::voxel::pipeline_set::VERTICES;
use wgpu::*;
mod record;
use record::loaded_image;

/// 着色器源码，后面接着合批生物的关节。
pub(crate) const SOURCE: &str = concat!(
    include_str!("motion.wgsl"),
    include_str!("voxel/shaders/creature_pose.wgsl")
);

/// 上一帧的实例，字段与 [`INSTANCE`] 相同，不取颜色。
const PREVIOUS: VertexBufferLayout<'static> = VertexBufferLayout {
    array_stride: INSTANCE.array_stride,
    step_mode: VertexStepMode::Instance,
    attributes: &[
        attribute(VertexFormat::Float32x3, 0, 6),
        attribute(VertexFormat::Float32x3, 12, 7),
        attribute(VertexFormat::Float32x4, 40, 8),
    ],
};
/// 动态模型只取位置，本帧和上一帧各一份。
const POSITION: VertexBufferLayout<'static> = VertexBufferLayout {
    array_stride: VERTICES.array_stride,
    step_mode: VertexStepMode::Vertex,
    attributes: &[attribute(VertexFormat::Float32x3, 0, 0)],
};
const POSITION_WAS: VertexBufferLayout<'static> = VertexBufferLayout {
    attributes: &[attribute(VertexFormat::Float32x3, 0, 1)],
    ..POSITION
};

const fn attribute(format: VertexFormat, offset: u64, shader_location: u32) -> VertexAttribute {
    VertexAttribute {
        format,
        offset,
        shader_location,
    }
}

pub struct Motion {
    layout: BindGroupLayout,
    globals: Buffer,
    /// 没有云时顶上的一个 0。
    no_clouds: TextureView,
    still: RenderPipeline,
    cubes: RenderPipeline,
    models: RenderPipeline,
    spaces: RenderPipeline,
    parts: RenderPipeline,
    creatures: RenderPipeline,
    /// 随风摆动的草叶。
    plants: RenderPipeline,
    sheets: RenderPipeline,
}

impl Motion {
    pub fn new(device: &Device) -> Self {
        let module = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("motion"),
            source: ShaderSource::Wgsl(SOURCE.into()),
        });
        let layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("motion"),
            entries: &[
                BindGroupLayoutEntry {
                    binding: 0,
                    visibility: ShaderStages::VERTEX_FRAGMENT,
                    ty: BindingType::Buffer {
                        ty: BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                BindGroupLayoutEntry {
                    binding: 1,
                    visibility: ShaderStages::FRAGMENT,
                    ty: BindingType::Texture {
                        sample_type: TextureSampleType::Depth,
                        view_dimension: TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                loaded_image(2),
                loaded_image(3),
            ],
        });
        let origins = crate::voxel::origin_layout(device);
        let pipelines = |groups: &[Option<&BindGroupLayout>]| {
            device.create_pipeline_layout(&PipelineLayoutDescriptor {
                label: Some("motion"),
                bind_group_layouts: groups,
                immediate_size: 0,
            })
        };
        let own = pipelines(&[Some(&layout)]);
        let with_origins = pipelines(&[Some(&layout), Some(&origins)]);
        let make = |vs, fs, layout, buffers: &[VertexBufferLayout], test: bool| {
            // 摆动那一遍还给火苗写反应遮罩，其余像素写 0。
            let both = vs == "sway";
            // 草叶层层叠叠，先按深度筛掉挡住的；主通道另算一遍顶点会差一点点，所以放宽。
            let layered = vs == "sway";
            // 整屏那一遍两样都写，半透明表面只写遮罩，其余只写运动。
            let both = both || vs == "screen";
            let mask = |on: bool| {
                if on {
                    ColorWrites::ALL
                } else {
                    ColorWrites::empty()
                }
            };
            let target = |format, write_mask| {
                Some(ColorTargetState {
                    format,
                    blend: None,
                    write_mask,
                })
            };
            device.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some(vs),
                layout: Some(layout),
                vertex: VertexState {
                    module: &module,
                    entry_point: Some(vs),
                    buffers,
                    compilation_options: Default::default(),
                },
                primitive: Default::default(),
                depth_stencil: Some(DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(false),
                    depth_compare: Some(if test || layered {
                        CompareFunction::LessEqual
                    } else {
                        CompareFunction::Always
                    }),
                    stencil: Default::default(),
                    bias: if layered {
                        DepthBiasState {
                            constant: -16,
                            slope_scale: -1.,
                            clamp: 0.,
                        }
                    } else {
                        Default::default()
                    },
                }),
                multisample: Default::default(),
                fragment: Some(FragmentState {
                    module: &module,
                    entry_point: Some(fs),
                    targets: &[
                        target(MOTION, mask(!test)),
                        target(REACTIVE, mask(test || both)),
                    ],
                    compilation_options: Default::default(),
                }),
                cache: None,
                multiview_mask: None,
            })
        };
        Self {
            still: make("screen", "still", &own, &[], false),
            cubes: make("cube", "shifted", &own, &[MESH, INSTANCE, PREVIOUS], false),
            models: make("model", "shifted", &own, &[POSITION, POSITION_WAS], false),
            spaces: make("carried", "shifted", &with_origins, &[VERTICES], false),
            parts: make(
                "part",
                "shifted",
                &own,
                &[POSITION, INSTANCES, INSTANCES_WAS],
                false,
            ),
            creatures: make(
                "creature",
                "shifted",
                &own,
                &[POSITION, JOINTS, CREATURES, CREATURES_WAS],
                false,
            ),
            plants: make("sway", "shifted", &with_origins, &[VERTICES], false),
            sheets: make("sheet", "wary", &with_origins, &[VERTICES], true),
            globals: device.create_buffer(&BufferDescriptor {
                label: Some("reprojection"),
                size: std::mem::size_of::<Reprojection>() as u64,
                usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            no_clouds: device
                .create_texture(&TextureDescriptor {
                    label: Some("no clouds"),
                    size: Default::default(),
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: TextureDimension::D2,
                    format: TextureFormat::Rg16Float,
                    usage: TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                })
                .create_view(&Default::default()),
            layout,
        }
    }
}

/// 自己会动、需要补画的东西。
pub struct Movers<'a> {
    /// 单位方块网格。
    pub mesh: &'a Buffer,
    pub cubes: &'a crate::geometry::Batch,
    pub voxels: Option<&'a crate::voxel::VoxelRenderer>,
    /// 打完光的画面。反光面里有会动的模型时才给，透明度记着哪些像素不该信历史。
    pub mirrors: Option<&'a TextureView>,
}

#[cfg(test)]
mod tests;
