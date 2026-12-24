//! 从 `voxel_app` 拆出：`draw`。

use super::*;

impl Play {
    pub(super) fn draw(&mut self, events: &ActiveEventLoop) -> Result<(), String> {
        // 看不见时由后台节拍推进，重绘链在这里断开。
        let size = self.window.inner_size();
        if self.pacer.hidden() || size.width == 0 || size.height == 0 {
            return Ok(());
        }
        let now = Instant::now();
        crate::trace::begin(now, self.pacer.background());
        let dt = self.catch_up(now, self.pacer.background())?;
        self.poll_remote();
        let input = self.sample(dt);
        self.sweep(&input, dt);
        let creative = self.vui.ui.mode() == crate::survival::Mode::Creative;
        self.overlay.sync_permissions(&mut self.game, creative);
        self.overlay.run_web_orders(&mut self.game);
        let (mut out, displayed, defer) = self.update_frame(&input, dt)?;
        self.forward_remote_edit();
        self.do_pick(&out);
        self.try_open_command(input.use_pressed && !input.movement.sneak, &out);
        self.tick_command(dt, &out);
        self.tick_crew(dt);
        crate::top_effects::sync(&mut self.gpu, &self.game);
        self.tell_light_flip();
        timed("upload", || {
            view::upload(&mut self.gpu, &mut self.game, &mut out)
        });
        self.on_life(&out, dt);
        self.show_fx(&out, dt);
        self.holding = out.holding.clone();
        self.notices.extend(out.notices.drain(..), now);
        self.show_save_notices(std::mem::take(&mut out.save_notices));
        let seconds = (now - self.start).as_secs_f32();
        let paused = self.vui.ui.paused();
        timed("overlay", || {
            self.overlay.update(&self.game, dt, seconds as f64, paused)
        });
        self.gpu.time_of_day = self.overlay.clock.fraction();
        self.hold_weather();
        self.weather
            .update(&mut self.gpu, &self.game, out.camera.eye, dt);
        let stats = self.game.stats();
        self.sync_overlay();
        self.sync_map();
        self.update_goal();
        let notice = self.notice_line(now);
        self.update_look(&out, input.movement.sneak);
        let cargo = self.cargo_marks();
        let (raw, camera) = (self.egui_input(), self.camera_view(&out));
        self.update_hand(&out, &input, camera, dt);
        let perf = (
            self.present.as_str(),
            self.display.frame_ms,
            self.gpu.gpu_ms(),
        );
        let mut hud = status::hud_info(&self.game, &self.vui.ui, notice.as_deref(), perf);
        self.finish_hud(&mut hud, &out);
        hud.hurt_flash = self.hurt.flash();
        let marks = self.frame_marks(&out, cargo);
        let (at, forward, up) = self.shaken_view(&out);
        view::set_submerged(&mut self.gpu, &self.game, at);
        view::set_spectacles(&mut self.gpu, &self.game, dt);
        let ctx = self.gui.egui_ctx().clone();
        if !self.pad_ui.is_empty() {
            self.vui.ui.push_events(self.pad_ui.drain(..));
        }
        let frame = Frame {
            eye: at,
            forward,
            up,
            seconds,
            landscape: &[],
            structures: &[],
            revision: 1,
            moving: &[],
            fov: self.fov(out.camera.fov_scale),
            far: self.far(),
        };
        let mut people = self.people(&out, input.use_pressed);
        let dock = self.command_dock_snapshot();
        let cmd = self.command.active();
        let digs = self
            .peers
            .sync_dig(&self.game, self.net.as_ref(), cmd, &out);
        let (others, avatars) = self.peers.visible(&self.game, at);
        people.seen.extend(others);
        self.moving.people = people;
        self.moving.debris = self.blasts.meshes(&self.game);
        self.moving
            .draw(&mut self.gpu, &mut self.game, &out.actors, &frame);
        players::draw_cracks(&mut self.gpu, &self.game, &out, cmd, &digs);
        #[cfg(feature = "factory")]
        view::set_breach(&mut self.gpu, self.vui.site_gaps());
        self.overlay.peek.apply(&mut self.gpu);
        let touch = (!self.vui.ui.open() && !self.overlay.captures()).then_some(&self.touch);
        let (paused_card, overlay, look) = (self.vui.ui.paused(), &self.overlay, hud.look);
        self.vui.ui.set_touch(self.touch.seen());
        let dock_act = std::cell::Cell::new(None);
        let full = timed("ui", || {
            self.vui.run(&mut self.game, &ctx, raw, &|c| {
                mw_graphics::players::draw_names(c, &frame, &avatars);
                overlay.draw(c, &hud);
                crate::probe::draw_netsim_badge(c);
                paused_card.then(|| overlay.draw_web_pairing_card(c, look));
                dock_act.set(command::panel::draw_opt(c, look, dock.as_ref()));
                touch.inspect(|t| t.draw(c, look));
            })
        });
        self.finish_dock(dock_act.get());
        self.forward_remote_inventory(dt);
        let deferred = defer
            && self.may_defer()
            && !out.vitals.dead
            && !self.hurt.active()
            && self.display.same_target(out.target);
        let mut agent_shot = None;
        if deferred {
            self.ready = Some(snapshot::Snapshot { frame, marks, full });
        } else {
            let shot = self.shot_path();
            let pre = shot.as_deref().map(crate::agent::stamp_shot);
            let frame = Frame {
                moving: &marks,
                ..frame
            };
            let draw_res = timed("render", || {
                self.gpu.draw(&frame, &ctx, full, shot.as_deref())
            });
            if let (Err(e), Some(path), Some(pre)) = (&draw_res, shot.as_deref(), pre.as_ref()) {
                crate::agent::after_shot_draw(path, pre, &Err(e.clone()));
            }
            draw_res?;
            agent_shot = shot.zip(pre);
            self.export_gpu();
        }
        self.report_shots();
        if let Some((path, pre)) = agent_shot {
            crate::agent::after_shot_draw(&path, &pre, &Ok(()));
        }
        crate::agent::poll_shot_timeout();
        let net = self.net.as_ref();
        crate::probe::gauges(stats.loaded, stats.live_meshes, &self.gpu, net);
        let priming = deferred && !displayed;
        if self
            .display
            .record(now, Instant::now(), out.target, priming)
        {
            crate::probe::draw_times(self.gpu.draw_times());
            #[cfg(feature = "lab")]
            self.serve_lab();
            crate::probe::frame();
        }
        self.finish_ui_frame(events);
        self.serve_keymap_request();
        // 首次填充只申请下一次重绘；上一份画面还没展示，不能再等一个限帧周期。
        self.watch_quality();
        if !priming {
            timed("pace", || self.limit_rate());
        }
        self.window.request_redraw();
        Ok(())
    }
}
