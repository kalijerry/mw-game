//! 静止图拷回显示图，再把这一面的投射体画上去。
use super::gather::Source;
use super::{FaceHits, MoverMaps};
use crate::voxel::creatures::Creatures;
use crate::voxel::dynamic::DynamicRing;
use crate::voxel::parts::Parts;
use crate::voxel::pipeline_set::PipelineSet;
use wgpu::*;

pub(in crate::voxel) struct Inputs<'a> {
    pub dynamic: &'a DynamicRing,
    pub unseen: &'a DynamicRing,
    pub creatures: &'a Creatures,
    pub parts: &'a Parts,
    pub origin: [i64; 2],
}

/// 画一面要用的东西。`groups` 是区块那三组，`face` 和 `stride` 是各面的投影。
pub(in crate::voxel::lamp_maps) struct Draw<'a> {
    pub inputs: &'a Inputs<'a>,
    pub pipelines: &'a PipelineSet,
    pub groups: &'a [BindGroup; 3],
    /// 模型顶点已是渲染原点坐标，原点缓冲绑全零的那份。
    pub zero_origin: &'a BindGroup,
    pub face: &'a BindGroup,
    pub stride: u64,
}

impl MoverMaps {
    /// `redrawn`：本帧静止内容重画过的面。显示图层是 `layers`。
    pub fn composite(
        &mut self,
        encoder: &mut CommandEncoder,
        layers: &[TextureView],
        redrawn: u64,
        draw: Option<&Draw<'_>>,
    ) {
        self.updated = 0;
        let Some(still) = &self.still else {
            return;
        };
        for (layer, FaceHits { hits, hash, live }) in self.faces.iter().enumerate() {
            let fresh = redrawn & (1 << layer) != 0;
            if !live || (!fresh && *hash == self.shown[layer]) {
                continue;
            }
            self.shown[layer] = *hash;
            self.updated += 1;
            let to = layers[layer].texture();
            let one = |texture| TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: Origin3d {
                    x: 0,
                    y: 0,
                    z: layer as u32,
                },
                aspect: TextureAspect::All,
            };
            let size = Extent3d {
                depth_or_array_layers: 1,
                ..to.size()
            };
            encoder.copy_texture_to_texture(one(&still.texture), one(to), size);
            let Some(draw) = draw.filter(|_| !hits.is_empty()) else {
                continue;
            };
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("lamp shadow movers"),
                color_attachments: &[],
                depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                    view: &layers[layer],
                    depth_ops: Some(Operations {
                        load: LoadOp::Load,
                        store: StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            let offset = (draw.stride * layer as u64) as u32;
            let casters = self.hits[hits.clone()]
                .iter()
                .map(|&i| &self.casters[i as usize].source);
            draw.record(&mut pass, offset, casters);
        }
    }
}

impl Draw<'_> {
    fn record<'c>(
        &self,
        pass: &mut RenderPass<'_>,
        offset: u32,
        casters: impl Iterator<Item = &'c Source>,
    ) {
        for (i, group) in self.groups.iter().enumerate() {
            pass.set_bind_group(i as u32, group, &[]);
        }
        pass.set_bind_group(3, self.face, &[offset]);
        let mut bound = None;
        for source in casters {
            let kind = std::mem::discriminant(source);
            if bound != Some(kind) {
                let (pipeline, group) = match source {
                    Source::Seen(_) | Source::Unseen(_) => {
                        (&self.pipelines.lamp_shadow, self.zero_origin)
                    }
                    Source::Creature { .. } => (&self.pipelines.lamp_creatures, &self.groups[2]),
                    Source::Part { .. } => (&self.pipelines.lamp_parts, &self.groups[2]),
                };
                let Some(pipeline) = pipeline else {
                    continue;
                };
                pass.set_pipeline(pipeline);
                pass.set_bind_group(2, group, &[]);
                bound = Some(kind);
            }
            match source {
                Source::Seen(range) => self.inputs.dynamic.draw_range(pass, range.clone()),
                Source::Unseen(range) => self.inputs.unseen.draw_range(pass, range.clone()),
                &Source::Creature { shape, instance } => {
                    self.inputs.creatures.draw_one(pass, shape, instance)
                }
                &Source::Part { shape, instance } => {
                    self.inputs.parts.draw_one(pass, shape, instance)
                }
            }
        }
    }
}
