//! 从 `framegen` 拆出：`generate`、`wait_turn`、`finish_generation`。

use super::*;

impl Renderer {
    /// 场景画完、界面还没叠时调用：铺出真实帧，能生成就录制生成帧并返回它的视图。
    pub(crate) fn generate(
        &mut self,
        encoder: &mut CommandEncoder,
        earlier: &mut Vec<CommandBuffer>,
        frame: &mw_scene::scene::Frame<'_>,
        target: &TextureView,
    ) -> Option<TextureView> {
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
        let paced = g.pace.arrive(now, steady);
        g.state = State::NoMotion;
        let (_, targets) = self.stage.kit()?;
        let temporal = targets.temporal.as_ref()?;
        g.state = g.pace.state();
        if !steady {
            g.generator.reset();
            return None;
        }
        if !(paced || offscreen) {
            // 跳过的帧不进生成器的历史。
            g.generator.reset();
            return None;
        }
        let mut lens = crate::view::Lens::new(frame, s.size);
        if self.voxel.as_ref().is_some_and(|v| v.caps().deferred) {
            lens.far = crate::view::DISTANT;
        }
        let slot = &images.slots[g.slot];
        let inputs = GenerateInputs {
            color: clean,
            color_texture: &images.clean.texture,
            depth: &targets.depth.view,
            depth_texture: &targets.depth.texture,
            motion: &temporal.motion.view,
            motion_texture: &temporal.motion.texture,
            out_texture: &slot.extra.texture,
            render: targets.render,
            display: targets.display,
            ahead: 0.5,
            delta_ms,
            near: crate::view::NEAR,
            far: lens.far,
            fovy: lens.fovy,
            aspect: lens.aspect,
            jitter: [0., 0.],
            reset: !steady,
            format: s.format,
        };
        let out = slot.extra.view.clone();
        match g
            .generator
            .record(&s.device, &s.queue, encoder, &inputs, &out)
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
        g.generated = true;
        Some(out)
    }

    /// 提交这一帧的命令之前调用：等呈现线程把上一帧要铺的画面都排进命令队列，返回等了多久。
    pub(crate) fn wait_turn(&self) -> Duration {
        let start = Instant::now();
        if let Some(p) = self.generation.as_ref().and_then(|g| g.presenter.as_ref()) {
            p.wait_turn();
        }
        start.elapsed()
    }

    /// 命令提交之后把这一份交给呈现线程。生成器这一帧出过错时，送完就撤掉。
    pub(crate) fn finish_generation(&mut self) {
        let Some(g) = &self.generation else { return };
        if let (Some(p), Some(images)) = (&g.presenter, &g.images) {
            let slot = &images.slots[g.slot];
            p.show(Pair {
                slot: g.slot,
                real: slot.real.view.clone(),
                extra: (g.generated)
                    .then(|| g.pace.half())
                    .flatten()
                    .map(|after| (slot.extra.view.clone(), after)),
            });
        }
        if self.generation_problem.is_some() {
            self.remove_frame_generator();
        }
    }
}
