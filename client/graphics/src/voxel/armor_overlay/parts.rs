//! 载具装甲受损叠加层的 WGPU 显卡资源：顶点格式、管线与动态缓冲。

use crate::pipeline::{Output, DEPTH};
use wgpu::*;

/// 拼接 `frame.wgsl` 后的完整 WGSL 着色器源码。
pub(crate) const SOURCE: &str = concat!(
    include_str!("../shaders/frame.wgsl"),
    include_str!("../shaders/armor_overlay.wgsl")
);

/// WGPU 与 Metal 双后端共用的 56 字节紧致装甲叠加层顶点布局。
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct ArmorOverlayGpuVertex {
    /// 相对于当前渲染原点的位置。
    pub pos: [f32; 3],
    /// 世界空间单位外法线。
    pub normal: [f32; 3],
    /// 定向条带贴图坐标（`uv.x` 沿条主轴）。
    pub uv: [f32; 2],
    /// `[damage, dent, scorch, oriented_seam_mask]`。
    pub params: [f32; 4],
    /// `[block_light, sky_light]`，范围 `0.0..=1.0`。
    pub light: [f32; 2],
}

pub(super) struct Parts {
    module: ShaderModule,
    layout: PipelineLayout,
    pub group: BindGroup,
    pub vertex_buf: Option<Buffer>,
    pub index_buf: Option<Buffer>,
    pub pipeline: Option<(Output, RenderPipeline)>,
}

impl Parts {
    pub(super) fn new(device: &Device, globals: &Buffer) -> Self {
        let group_layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("armor_overlay"),
            entries: &[BindGroupLayoutEntry {
                binding: 0,
                visibility: ShaderStages::VERTEX_FRAGMENT,
                ty: BindingType::Buffer {
                    ty: BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let group = device.create_bind_group(&BindGroupDescriptor {
            label: Some("armor_overlay"),
            layout: &group_layout,
            entries: &[BindGroupEntry {
                binding: 0,
                resource: globals.as_entire_binding(),
            }],
        });
        let layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("armor_overlay"),
            bind_group_layouts: &[Some(&group_layout)],
            immediate_size: 0,
        });
        Self {
            module: device.create_shader_module(ShaderModuleDescriptor {
                label: Some("armor_overlay"),
                source: ShaderSource::Wgsl(SOURCE.into()),
            }),
            layout,
            group,
            vertex_buf: None,
            index_buf: None,
            pipeline: None,
        }
    }

    pub(super) fn write_mesh(
        &mut self,
        device: &Device,
        queue: &Queue,
        vertices: &[ArmorOverlayGpuVertex],
        indices: &[u32],
    ) {
        ensure_buf(
            device,
            queue,
            &mut self.vertex_buf,
            "armor_overlay vb",
            BufferUsages::VERTEX,
            bytemuck::cast_slice(vertices),
        );
        ensure_buf(
            device,
            queue,
            &mut self.index_buf,
            "armor_overlay ib",
            BufferUsages::INDEX,
            bytemuck::cast_slice(indices),
        );
    }

    pub(super) fn build(&self, device: &Device, output: Output) -> RenderPipeline {
        let attrs = vertex_attr_array![
            0 => Float32x3,
            1 => Float32x3,
            2 => Float32x2,
            3 => Float32x4,
            4 => Float32x2
        ];
        device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("armor_overlay"),
            layout: Some(&self.layout),
            vertex: VertexState {
                module: &self.module,
                entry_point: Some("armor_overlay_vs"),
                buffers: &[VertexBufferLayout {
                    array_stride: std::mem::size_of::<ArmorOverlayGpuVertex>() as u64,
                    step_mode: VertexStepMode::Vertex,
                    attributes: &attrs,
                }],
                compilation_options: Default::default(),
            },
            primitive: PrimitiveState {
                cull_mode: Some(Face::Back),
                ..Default::default()
            },
            depth_stencil: Some(DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(false),
                depth_compare: Some(CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: DepthBiasState {
                    constant: -3,
                    slope_scale: -1.5,
                    clamp: 0.0,
                },
            }),
            multisample: MultisampleState {
                count: output.samples,
                ..Default::default()
            },
            fragment: Some(FragmentState {
                module: &self.module,
                entry_point: Some("armor_overlay_fs"),
                targets: &[Some(ColorTargetState {
                    format: output.format,
                    blend: Some(BlendState::ALPHA_BLENDING),
                    write_mask: ColorWrites::COLOR,
                })],
                compilation_options: Default::default(),
            }),
            cache: None,
            multiview_mask: None,
        })
    }
}

fn ensure_buf(
    device: &Device,
    queue: &Queue,
    slot: &mut Option<Buffer>,
    label: &str,
    usage: BufferUsages,
    bytes: &[u8],
) {
    let need = bytes.len().max(64) as u64;
    if slot.as_ref().is_none_or(|b| b.size() < need) {
        *slot = Some(device.create_buffer(&BufferDescriptor {
            label: Some(label),
            size: need.next_power_of_two(),
            usage: usage | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        }));
    }
    if let Some(buf) = slot.as_ref() {
        queue.write_buffer(buf, 0, bytes);
    }
}
