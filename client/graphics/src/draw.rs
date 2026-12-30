//! 从 `lib` 拆出：`draw`。

use super::*;
#[cfg(any(target_os = "windows", target_os = "linux"))]
use crate::window_worker::WindowFrame;

impl Renderer {
    pub fn draw(
        &mut self,
        frame: &Frame<'_>,
        ctx: &egui::Context,
        out: egui::FullOutput,
        file: Option<&Path>,
    ) -> Result<(), String> {
        self.draw_inner(
            frame,
            ctx,
            out,
            file,
            #[cfg(any(target_os = "windows", target_os = "linux"))]
            None,
        )
    }

    pub(crate) fn draw_inner(
        &mut self,
        frame: &Frame<'_>,
        ctx: &egui::Context,
        mut out: egui::FullOutput,
        file: Option<&Path>,
        #[cfg(any(target_os = "windows", target_os = "linux"))] defer: Option<
            &mut dyn FnMut(WindowFrame) -> Result<(), String>,
        >,
    ) -> Result<(), String> {
        self.follow(frame.eye);
        self.set_egui_textures(&out.textures_delta.set);
        let mut slot_wait = Duration::ZERO;
        // 装了生成器时窗口画面在呈现线程手里，这里画进一份待送出的贴图。
        let (clean, queued) = self.begin_generation(&mut slot_wait).unzip();
        let queued = queued.flatten();
        let s = &self.screen;
        let (present, acquired) = s.acquire()?;
        let window = queued.as_ref().or(present.as_ref().map(|p| &p.texture));
        // Window frames are copied out once drawn; offscreen tools draw into their own texture.
        let snapshot = file
            .filter(|_| window.is_none())
            .map(|_| capture::texture(&s.device, s.size, s.format));
        let copy_out = self.shots.window_copy(
            file,
            window.is_some(),
            queued.is_some() || s.can_copy_surface(),
        );
        if let Some(texture) = snapshot.as_ref().or(window).or(self.scratch.as_ref()) {
            let target = texture.create_view(&Default::default());
            let mut encoder = s.device.create_command_encoder(&Default::default());
            let t1 = Instant::now();
            if let Some(t) = &mut self.screen.timer {
                t.begin(&mut encoder);
            }
            let cubes = origin::Cubes::new(self.origin, frame);
            let local = cubes.frame(self.origin, frame);
            let world = clean.as_ref().unwrap_or(&target);
            let mut earlier = self.scene(&mut encoder, &local, world);
            self.draw_glass_backdrop(&mut encoder, ctx, world, &mut out.shapes);
            let made = self.generate(&mut encoder, &mut earlier, &local, &target);
            if let Some(t) = self.screen.timer.as_ref().filter(|_| clean.is_some()) {
                t.mark(&mut encoder, "framegen");
            }
            let targets = (&target, made.as_deref().unwrap_or_default());
            self.draw_hand(&mut encoder, targets);
            let scene = t1.elapsed();
            mw_trace::past("draw.scene", t1, t1 + scene);
            let t2 = Instant::now();
            let (extra, hud_parts) =
                self.draw_hud(&mut encoder, targets, ctx, out.shapes, out.pixels_per_point);
            let hud = t2.elapsed();
            let s = &self.screen;
            let window = window.filter(|_| copy_out);
            let readback =
                capture::Shots::record(&s.device, &mut encoder, snapshot.as_ref(), window);
            if let Some(t) = &mut self.screen.timer {
                t.end(&mut encoder, "hud");
            }
            let pending_turn = self.request_turn();
            let start = Instant::now();
            let finished = encoder.finish();
            let finish = start.elapsed();
            mw_trace::past("draw.finish", start, start + finish);
            let prepare = self
                .voxel
                .as_ref()
                .map_or([Duration::ZERO; 4], |v| v.prepare_times());
            let detail = DrawDetail::of(prepare, hud_parts);
            let turn_wait = pending_turn.map_or(Duration::ZERO, |turn| turn.wait());
            #[cfg(any(target_os = "windows", target_os = "linux"))]
            let present = match (defer, present) {
                (Some(submit), Some(surface)) => {
                    earlier.extend(extra);
                    earlier.push(finished);
                    let times = DrawTimes::of(
                        [acquired, scene, hud, finish, Duration::ZERO],
                        [slot_wait, turn_wait],
                        detail,
                    );
                    return submit(WindowFrame {
                        queue: self.screen.queue.clone(),
                        commands: earlier,
                        surface,
                        times,
                        free: out.textures_delta.free,
                    });
                }
                (_, present) => present,
            };
            let s = &self.screen;
            let t3 = Instant::now();
            let index = s
                .queue
                .submit(earlier.into_iter().chain(extra).chain([finished]));
            let submit = t3.elapsed();
            mw_trace::past("draw.submit", t3, t3 + submit);
            s.backlog.submitted(index);
            if let Some(t) = &mut self.screen.timer {
                t.collect(&self.screen.device, &self.screen.queue);
            }
            let present = present.map_or(Duration::ZERO, |surface| {
                let start = Instant::now();
                surface.present();
                let elapsed = start.elapsed();
                mw_trace::past("draw.present", start, start + elapsed);
                elapsed
            });
            self.finish_generation();
            let s = &self.screen;
            self.times = DrawTimes::of(
                [acquired, scene, hud, finish + submit, present],
                [slot_wait, turn_wait],
                detail,
            );
            if let (Some(readback), Some(path)) = (readback, file) {
                let offscreen = snapshot.is_some();
                self.shots.submitted(&s.device, readback, path, offscreen)?;
            }
        }
        self.free_egui_textures(out.textures_delta.free);
        Ok(())
    }
}
