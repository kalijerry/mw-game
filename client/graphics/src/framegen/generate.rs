//! 录制帧生成命令并把结果交给呈现线程。

use super::*;

impl Renderer {
    /// 场景画完、界面还没叠时调用：铺出真实帧，能生成就录制生成帧并返回它的视图。
    pub(crate) fn generate(
        &mut self,
        encoder: &mut CommandEncoder,
        earlier: &mut Vec<CommandBuffer>,
        frame: &mw_scene::scene::Frame<'_>,
        target: &TextureView,
    ) -> Option<Vec<TextureView>> {
        let g = self.generation.as_mut()?;
        let images = g.images.as_ref()?;
        let s = &self.screen;
        let clean = &images.clean.view;
        self.stage
            .blit
            .draw(&s.device, encoder, clean, target, false);
        let steady = !self.stage.history.cut();
        let offscreen = g.presenter.is_none();
        let now = Instant::now();
        let delta_ms = g
            .last_at
            .replace(now)
            .filter(|_| !offscreen)
            .map_or(1000. / 60., |t| (now - t).as_secs_f32() * 1000.);
        let slot = &images.slots[g.slot];
        let capacity = slot.extra.len();
        g.state = State::NoMotion;
        let Some((targets, temporal)) = self
            .stage
            .kit()
            .and_then(|(_, t)| t.temporal.as_ref().map(|motion| (t, motion)))
        else {
            g.pace.arrive(now, false, 0);
            g.generator.reset();
            return None;
        };
        let paced = g.pace.arrive(now, steady, capacity);
        let count = if offscreen { capacity } else { paced };
        let scene = (!offscreen).then_some(frame.seconds);
        let scale = g.pace.motion_scale(scene, count);
        g.state = g.pace.state();
        if !steady {
            g.generator.reset();
            return None;
        }
        if count == 0 {
            // 跳过的帧不进生成器的历史。
            g.generator.reset();
            return None;
        }
        let mut lens = crate::view::Lens::new(frame, s.size);
        if self.voxel.as_ref().is_some_and(|v| v.caps().deferred) {
            lens.far = crate::view::DISTANT;
        }
        let mut views = Vec::with_capacity(count);
        for (phase, image) in slot.extra.iter().take(count).enumerate() {
            let inputs = GenerateInputs {
                color: clean,
                color_texture: &images.clean.texture,
                depth: &targets.depth.view,
                depth_texture: &targets.depth.texture,
                motion: &temporal.motion.view,
                motion_texture: &temporal.motion.texture,
                out_texture: &image.texture,
                render: targets.render,
                display: targets.display,
                ahead: (phase + 1) as f32 / (count + 1) as f32 * scale,
                delta_ms,
                near: crate::view::NEAR,
                far: lens.far,
                fovy: lens.fovy,
                aspect: lens.aspect,
                jitter: [0., 0.],
                reset: !steady,
                format: s.format,
            };
            let out = image.view.clone();
            match g
                .generator
                .record_phase(&s.device, &s.queue, encoder, &inputs, &out, phase)
            {
                Ok(None) => {}
                Ok(Some(own)) => {
                    let rest = s.device.create_command_encoder(&Default::default());
                    earlier.push(std::mem::replace(encoder, rest).finish());
                    earlier.push(own);
                }
                Err(why) => {
                    self.generation_problem = Some(why);
                    return None;
                }
            }
            views.push(out);
        }
        g.generated = count;
        Some(views)
    }

    /// 录完绘制后通知呈现线程。还有待铺画面时，返回真正提交前要等的许可。
    pub(crate) fn request_turn(&self) -> Option<PendingTurn<'_>> {
        self.generation.as_ref()?.presenter.as_ref()?.request_turn()
    }

    /// 命令提交之后把这一份交给呈现线程。生成器这一帧出过错时，送完就撤掉。
    pub(crate) fn finish_generation(&mut self) {
        let Some(g) = &self.generation else { return };
        if let (Some(p), Some(images)) = (&g.presenter, &g.images) {
            mw_trace::zone!("framegen.handoff");
            let slot = &images.slots[g.slot];
            let mut extra = Vec::with_capacity(g.generated);
            if let Some(half) = g.pace.half() {
                for (phase, image) in slot.extra.iter().take(g.generated).enumerate() {
                    let after = half.mul_f64(2. * (phase + 1) as f64 / (g.generated + 1) as f64);
                    extra.push((image.view.clone(), after));
                }
            }
            p.show(Pair {
                slot: g.slot,
                real: slot.real.view.clone(),
                extra,
            });
        }
        if self.generation_problem.is_some() {
            self.remove_frame_generator();
        }
    }
}
