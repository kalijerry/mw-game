//! 从 `shadow_layer` 拆出：`select_shadow_casters`、`draw_shadow`、`draw_layer`。

use super::*;

impl VoxelRenderer {
    /// Origins are shared with the main pass and already written by `prepare`.
    pub(in super::super) fn select_shadow_casters(
        &mut self,
        device: &Device,
        queue: &Queue,
        eye: Vec3,
    ) {
        mw_trace::zone!("draw.scene.shadow.casters");
        let near = self.shadow.as_ref().map_or(shadow::RADIUS, |s| s.radius);
        let radii = [near, shadow::FAR.1];
        for (i, (layer, radius)) in self.casters.iter_mut().zip(radii).enumerate() {
            if layer.dirty {
                let (sun, limit) = (layer.cache.sun(), layer.limit);
                let gpu = (device, queue);
                layer.casters.select_with_frames(
                    &self.chunks,
                    gpu,
                    (eye, radius),
                    sun,
                    limit,
                    i == 0,
                );
            }
        }
        if self.casters[0].dirty {
            self.ready_stained(device);
        }
        if self.shadow_on && self.shadow.as_ref().is_some_and(|s| s.mixed.is_some()) {
            // 会动的影子画在近处那张上，变了就要重新复制。
            let parts = self.casting_movers() || self.parts.cast_before;
            let [near, far] = &self.casters;
            let layers = [
                (&near.cache, near.dirty || parts, near.limit),
                (&far.cache, far.dirty, far.limit),
            ];
            self.spaces
                .select_shadows((device, queue), layers, radii, self.shadow.as_ref());
        }
    }

    /// Renders the sun shadow maps that are dirty, batched by arena page. Call before
    /// the main pass; does nothing when both are clean, on the baseline tier, or with the sun too low.
    /// `timer` gets a mark for each map.
    pub(crate) fn draw_shadow(&self, encoder: &mut CommandEncoder, timer: Option<&GpuTimer>) {
        let Some(shadow) = &self.shadow else {
            return;
        };
        mw_trace::zone!("draw.scene.shadow.record");
        let targets = [
            (
                "shadow",
                shadow.still.as_ref().unwrap_or(&shadow.view),
                &self.pipelines.shadow,
                self.pipelines.frame_shadow.as_ref(),
            ),
            (
                "shadow_far",
                &shadow.far_view,
                &self.pipelines.far_shadow,
                None,
            ),
        ];
        for (i, (layer, target)) in self.casters.iter().zip(targets).enumerate() {
            let (name, view, pipeline, frames) = target;
            if let Some(pipeline) = pipeline.as_ref().filter(|_| layer.dirty) {
                self.draw_layer(encoder, layer, view, pipeline, frames, timer);
            }
            if i == 0 {
                self.draw_stained(encoder, shadow);
                self.overlay_parts(encoder, timer);
            }
            if let Some(pipeline) = pipeline {
                self.draw_moving_shadows(encoder, shadow, i, pipeline, frames);
            }
            // 没重画也打点：报告里这一步是 0，而不是缺一行。
            if let Some(t) = timer {
                t.mark(encoder, name);
            }
        }
    }

    pub(super) fn draw_layer(
        &self,
        encoder: &mut CommandEncoder,
        layer: &ShadowLayer,
        view: &TextureView,
        pipeline: &RenderPipeline,
        frames: Option<&RenderPipeline>,
        timer: Option<&GpuTimer>,
    ) {
        let mut pass = self.shadow_pass(encoder, view, LoadOp::Clear(1.), timer);
        pass.set_pipeline(pipeline);
        layer.casters.record(&mut pass, &self.arena);
        if let Some(frames) = frames {
            pass.set_pipeline(frames);
            layer
                .casters
                .record_frames(&mut pass, &self.translucent_arena);
        }
        if let Some(t) = timer {
            t.close(&mut pass);
        }
    }
}
