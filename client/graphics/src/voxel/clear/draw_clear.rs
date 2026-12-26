//! 从 `clear` 拆出：`draw_clear`、`settle_clear`、`begin`。

use super::*;

pub(super) fn begin<'e>(
    encoder: &'e mut CommandEncoder,
    view: &TextureView,
    load: LoadOp<Color>,
    depth: &TextureView,
    write: bool,
) -> RenderPass<'e> {
    encoder.begin_render_pass(&RenderPassDescriptor {
        label: Some("clear"),
        color_attachments: &[Some(RenderPassColorAttachment {
            depth_slice: None,
            view,
            resolve_target: None,
            ops: Operations {
                load,
                store: StoreOp::Store,
            },
        })],
        depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
            view: depth,
            depth_ops: write.then_some(Operations {
                load: LoadOp::Load,
                store: StoreOp::Store,
            }),
            stencil_ops: None,
        }),
        ..Default::default()
    })
}

impl VoxelRenderer {
    /// 画水后面或水前面的冰和玻璃。
    pub(in super::super) fn draw_clear(
        &self,
        encoder: &mut CommandEncoder,
        [color, depth]: [&Texture; 2],
        side: Side,
        timer: Option<&GpuTimer>,
    ) {
        let Some((clear, p, sheets)) = self.thick() else {
            return;
        };
        // 玻璃仍读原图和深度，只有冰的折射需要缩小的各级。
        let copy_behind = |encoder: &mut CommandEncoder| {
            clear.behind.copy(encoder, color, depth);
            if sheets.ice {
                clear.soften.run(encoder, &clear.steps);
            }
        };
        copy_behind(encoder);
        let [color, depth] = [color, depth].map(|t| t.create_view(&Default::default()));
        if matches!(side, Side::BehindWater) {
            let far = Color {
                r: NOTHING,
                g: NOTHING,
                ..Color::BLACK
            };
            let mut pass = begin(encoder, &clear.marks, LoadOp::Clear(far), &depth, false);
            self.draw_thick(&mut pass, &p.marks, clear, 0);
        }
        // 一块冰后面还有一块时，后面的先画。不能按颜色留光时，最近的那块要读到后面那块，再复制一次。
        for (k, pipeline) in p.drawn[side as usize].iter().enumerate() {
            if k > 0 && !p.dual {
                copy_behind(encoder);
            }
            let mut pass = begin(encoder, &color, LoadOp::Load, &depth, false);
            if let Some(t) = timer {
                t.open(&mut pass);
            }
            self.draw_thick(&mut pass, pipeline, clear, 1);
            if let Some(t) = timer {
                t.close(&mut pass);
            }
        }
        if let Some(t) = timer {
            t.mark(encoder, "glass");
        }
    }

    /// 冰的表面写进深度和受光的那一层，雾、景深和运动信息才按冰算，不按冰后面的东西算。
    /// 镜头在水里时水下的通道靠深度认水面，不能改。
    pub(in super::super) fn settle_clear(&self, encoder: &mut CommandEncoder, depth: &Texture) {
        let light = self.geometry.as_ref().map(|g| &g.layers[pipelines::LIGHT]);
        let Some(((clear, p, sheets), light)) = self.thick().zip(light) else {
            return;
        };
        if !sheets.ice || self.is_sunk() {
            return;
        }
        let depth = depth.create_view(&Default::default());
        let mut pass = begin(encoder, light, LoadOp::Load, &depth, true);
        self.draw_thick(&mut pass, &p.settle, clear, 1);
    }
}
