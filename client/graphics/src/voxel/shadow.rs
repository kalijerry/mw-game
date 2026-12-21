//! Sun shadow map resources for the high tier.
use super::pack::ShaderPack;
use crate::pipeline::DEPTH;
use wgpu::*;

/// Shadow map edge in texels, and the half-width in blocks it covers.
pub const SIZE: u32 = 2048;
pub const RADIUS: f32 = 64.;

pub struct Shadow {
    pub view: TextureView,
    pub group: BindGroup,
    pub pipeline: RenderPipeline,
}

pub(super) fn layout(device: &Device) -> BindGroupLayout {
    device.create_bind_group_layout(&BindGroupLayoutDescriptor {
        label: Some("voxel shadow"),
        entries: &[
            BindGroupLayoutEntry {
                binding: 0,
                visibility: ShaderStages::FRAGMENT,
                ty: BindingType::Texture {
                    sample_type: TextureSampleType::Depth,
                    view_dimension: TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            BindGroupLayoutEntry {
                binding: 1,
                visibility: ShaderStages::FRAGMENT,
                ty: BindingType::Sampler(SamplerBindingType::Comparison),
                count: None,
            },
        ],
    })
}

/// Depth texture, its sampling group and the depth-only pipeline that fills it.
pub(super) fn create(
    device: &Device,
    module: &ShaderModule,
    layout: &BindGroupLayout,
    pass_layout: &PipelineLayout,
    buffers: &[VertexBufferLayout],
    pack: &ShaderPack,
) -> Option<Shadow> {
    (pack.tier == super::pack::Tier::High).then(|| {
        let texture = device.create_texture(&TextureDescriptor {
            label: Some("voxel shadow map"),
            size: Extent3d {
                width: SIZE,
                height: SIZE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: DEPTH,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = texture.create_view(&TextureViewDescriptor::default());
        let sampler = device.create_sampler(&SamplerDescriptor {
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            compare: Some(CompareFunction::LessEqual),
            address_mode_u: AddressMode::ClampToEdge,
            address_mode_v: AddressMode::ClampToEdge,
            ..Default::default()
        });
        let group = device.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout,
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: BindingResource::TextureView(&view),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: BindingResource::Sampler(&sampler),
                },
            ],
        });
        let pipeline = device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("voxel shadow"),
            layout: Some(pass_layout),
            vertex: VertexState {
                module,
                entry_point: Some("shadow_vs"),
                buffers,
                compilation_options: Default::default(),
            },
            primitive: PrimitiveState {
                cull_mode: Some(Face::Back),
                ..Default::default()
            },
            depth_stencil: Some(DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(true),
                depth_compare: Some(CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: DepthBiasState {
                    constant: 2,
                    slope_scale: 2.,
                    clamp: 0.,
                },
            }),
            multisample: MultisampleState::default(),
            fragment: None,
            cache: None,
            multiview_mask: None,
        });
        Shadow {
            view,
            group,
            pipeline,
        }
    })
}

impl super::VoxelRenderer {
    /// Picks chunks near the viewer that may cast shadows into view, sorts them
    /// by arena page for batched rendering, and uploads the indirect args. Origins
    /// are shared with the main pass and already written by `prepare`.
    pub(super) fn select_shadow_casters(
        &mut self,
        device: &Device,
        queue: &Queue,
        eye: glam::Vec3,
    ) {
        if !self.shadow_on {
            self.shadow_plan.clear();
            return;
        }
        if !self.shadow_dirty {
            return;
        }
        let reach = (RADIUS + 14.) * (RADIUS + 14.);
        let table = &self.chunks;
        let near = (0..table.len() as u32).filter(|&slot| {
            table.chunk(slot).opaque.is_some()
                && super::select::distance_sq(table, slot, eye) <= reach
        });
        self.shadow_order.sort(table, eye, near);
        self.shadow_order.truncate(super::MAX_SHADOW);
        super::select::plan_opaque(
            table,
            &self.shadow_order,
            &mut self.shadow_heads,
            &mut self.shadow_plan,
        );
        if let Some(args) = &mut self.indirect {
            args.shadow
                .write_bytes(device, queue, bytemuck::cast_slice(&self.shadow_plan.cmds));
        }
    }

    /// Renders the sun shadow map when dirty, batched by arena page.
    /// Call before the main pass; skips cleanly when clean, baseline tier, or sun too low.
    pub fn draw_shadow(&self, encoder: &mut CommandEncoder) {
        let Some(shadow) = self
            .shadow
            .as_ref()
            .filter(|_| self.shadow_on && self.shadow_dirty)
        else {
            return;
        };
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("voxel shadow"),
            color_attachments: &[],
            depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                view: &shadow.view,
                depth_ops: Some(Operations {
                    load: LoadOp::Clear(1.),
                    store: StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_pipeline(&shadow.pipeline);
        pass.set_bind_group(0, &self.groups[0], &[]);
        pass.set_bind_group(1, &self.groups[1], &[]);
        pass.set_bind_group(2, &self.groups[2], &[]);
        super::batch::record_plan(
            &mut pass,
            &self.arena,
            &self.shadow_plan,
            self.indirect.as_ref().map(|args| args.shadow.buffer()),
        );
    }
}
