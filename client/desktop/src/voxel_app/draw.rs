//! 从 `voxel_app` 拆出：`draw`。

use super::*;

impl Play {
    pub(super) fn draw(&mut self, events: &ActiveEventLoop) -> Result<(), String> {
        let size = self.window.inner_size();
        if self.pacer.hidden() || size.width == 0 || size.height == 0 {
            return Ok(());
        }
        let now = Instant::now();
        crate::trace::begin(now);
        let whole = mw_telemetry::trace::Span::named("main");
        let dt = self.catch_up(now, self.pacer.background())?;
        begin_chunk_diag(&mut self.game, self.net.as_ref(), self.host.is_some());
        let was_open = self.vui.ui.open();
        self.poll_remote();
        let input = self.sample(dt);
        let spy_key = self
            .vui
            .ui
            .player()
            .held()
            .map(|s| self.vui.ui.items().get(s.item).key.as_str());
        self.game
            .step_spyglass(spy_key, input.use_held && !self.vui.ui.open(), dt);
        self.sweep(&input, dt);
        let creative = self.vui.ui.mode() == crate::survival::Mode::Creative;
        self.overlay.sync_permissions(&mut self.game, creative);
        self.overlay.run_web_orders(&mut self.game);
        let mut out = self.update_frame(&input, dt);
        self.forward_remote_edit();
        self.do_pick(&out);
        self.try_open_command(input.use_pressed && !input.movement.sneak, &out);
        self.tick_command(dt, &out);
        self.tick_crew(dt);
        self.gpu.sync_top_effects(&self.game);
        self.tell_light_flip();
        timed("upload", || {
            self.gpu.upload_world_frame(&mut self.game, &mut out)
        });
        sync_chunk_diag(&mut self.game, self.net.as_ref(), &out.meshes);
        self.on_life(&out, dt);
        #[cfg(feature = "trials")]
        self.step_tour(std::time::Duration::from_secs_f32(dt));
        let (g, peers, p) = (&mut self.game, &self.peers, &mut self.particles);
        self.moving
            .step_drops(g, p, dt, |g, id| peers.chest_of(g, id));
        timed("fx", || self.show_fx(&out, dt));
        self.holding = out.holding.clone();
        self.notices.extend(out.notices.drain(..), now);
        let seconds = (now - self.start).as_secs_f32();
        let paused = self.vui.ui.paused();
        timed("overlay", || {
            self.overlay.update(&self.game, dt, seconds as f64, paused)
        });
        self.gpu.set_time_of_day(self.overlay.clock.fraction());
        self.hold_weather();
        timed("weather", || {
            self.gpu
                .update_weather(&mut self.weather, &self.game, out.camera.eye, dt)
        });
        let stats = self.game.stats();
        self.sync_overlay();
        timed("map", || self.sync_map());
        timed("goal", || self.update_goal());
        #[cfg(feature = "factory")]
        self.tick_demo(now);
        let notice = self.notice_line(now);
        timed("look", || self.update_look(&out, input.movement.sneak));
        let cargo = timed("cargo", || self.cargo_marks());
        let (mut raw, camera) = (self.egui_input(was_open), self.camera_view(&out));
        let k = self.window.scale_factor() as f32;
        let logical_size = (size.width as f32 / k, size.height as f32 / k);
        let victory_open = self.overlay.victory_open()
            || self.overlay.magic_victory_open()
            || self.overlay.bio_victory_open()
            || self.overlay.combat_victory_open();
        let opened = !victory_open
            && (self
                .overlay
                .sync_mainline_victory(&mut self.game, logical_size)
                || self
                    .overlay
                    .sync_expedition_victory(&mut self.game, logical_size)
                || self
                    .overlay
                    .sync_magic_victory(self.game.magic_hud_mut(), logical_size)
                || self
                    .overlay
                    .sync_bio_victory(self.game.bio_hud_mut(), logical_size)
                || self.overlay.sync_combat_victory(&self.game, logical_size));
        if opened {
            self.sync_cursor();
        }
        if victory_open || opened {
            let t = raw.time.unwrap_or(seconds as f64);
            if self.overlay.victory_open() {
                self.overlay.feed_victory_egui(&raw.events, t, logical_size);
            } else if self.overlay.magic_victory_open() {
                self.overlay
                    .feed_magic_victory_egui(&raw.events, t, logical_size);
            } else if self.overlay.bio_victory_open() {
                self.overlay
                    .feed_bio_victory_egui(&raw.events, t, logical_size);
            } else if self.overlay.combat_victory_open() {
                self.overlay
                    .feed_combat_victory_egui(&raw.events, t, logical_size);
            }
            raw.events.clear();
        }
        timed("hand", || self.update_hand(&out, &input, camera, dt));
        let perf = (
            self.present.as_str(),
            self.display.frame_ms,
            self.gpu.gpu_ms(),
        );
        let (at, forward, up) = self.shaken_view(&out);
        let immersion = view::Immersion::at(&self.game, at);
        let mut hud = status::hud_info(
            &self.game,
            &self.vui.ui,
            notice.as_deref(),
            perf,
            immersion.in_lava,
        );
        self.finish_hud(&mut hud, &out);
        hud.hurt_flash = self.hurt.flash();
        hud.instruments.spyglass_zoom = self.game.spyglass_zoom();
        hud.instruments.day_fraction = self.overlay.clock.fraction();
        hud.phase_sec = seconds;
        let marks = self.frame_marks(&out, cargo);
        self.gpu.set_submerged(immersion);
        self.gpu.set_spectacles(&self.game, dt);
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
        let signs = self.tour_signs(at);
        let (others, avatars) = self.peers.visible(&self.game, at);
        people.seen.extend(others);
        self.moving.people = people;
        self.moving.debris = self.blasts.meshes(&self.game);
        timed("moving", || {
            self.gpu
                .draw_moving(&mut self.moving, &mut self.game, &out.actors, &frame)
        });
        self.gpu.draw_cracks(&self.game, &out, cmd, &digs);
        #[cfg(feature = "factory")]
        self.gpu.set_breach(self.vui.site_gaps());
        self.gpu.apply_peek(&mut self.overlay.peek);
        let touch = (!self.vui.ui.open() && !self.overlay.captures()).then_some(&self.touch);
        let external_quest = self.overlay.shows_quest_goal(&hud);
        self.vui.ui.ui.set_quest_tracker_external(external_quest);
        let (paused_card, overlay, look) = (self.vui.ui.paused(), &self.overlay, hud.look);
        self.vui.ui.set_touch(self.touch.seen());
        let dock_act = std::cell::Cell::new(None);
        let previous_backend = self.vui.ui.ui.settings.graphics_backend;
        #[cfg(feature = "factory")]
        let menu = matches!(
            &self.vui.ui.ui.screen,
            mw_ui::Screen::Menu(m) if m.page == mw_ui::menu::Page::Main
        );
        let full = timed("ui", || {
            self.vui.run(&mut self.game, &ctx, raw, &|c| {
                mw_graphics::players::draw_names(c, &frame, &avatars);
                mw_graphics::players::draw_signs(c, &frame, &signs);
                timed("ui.overlay.hud", || overlay.draw(c, &hud));
                #[cfg(feature = "factory")]
                if menu {
                    self.remote_inv.draw_config_copies(c);
                }
                crate::probe::draw_netsim_badge(c);
                paused_card.then(|| overlay.draw_web_pairing_card(c, look));
                dock_act.set(command::panel::draw_opt(c, look, dock.as_ref()));
                touch.inspect(|t| t.draw(c, look));
                #[cfg(feature = "factory")]
                self.demo.as_deref().inspect(|preview| preview.draw(c));
            })
        });
        if self.vui.ui.ui.settings.graphics_backend != previous_backend {
            self.save_settings_now();
        }
        self.finish_dock(dock_act.get());
        self.forward_remote_inventory(dt);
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
        let agent_shot = shot.zip(pre);
        self.export_gpu();
        self.report_shots();
        if let Some((path, pre)) = agent_shot {
            crate::agent::after_shot_draw(&path, &pre, &Ok(()));
        }
        crate::agent::poll_shot_timeout();
        let net = self.net.as_ref();
        crate::probe::gauges(stats.loaded, stats.live_meshes, self.gpu.as_ref(), net);
        self.display.record(now, Instant::now());
        crate::probe::draw_times(self.gpu.draw_times());
        #[cfg(feature = "lab")]
        self.serve_lab();
        crate::probe::frame();
        self.finish_ui_frame(events);
        self.serve_keymap_request();
        self.watch_quality();
        self.limit_rate();
        self.window.request_redraw();
        drop(whole);
        crate::trace::ended(Instant::now());
        Ok(())
    }
}

/// 加载页在消费第一批区块前挂接，游戏里跟随开发者开关。
pub(super) fn begin_chunk_diag(
    game: &mut VoxelGame,
    net: Option<&mw_net::NetSession>,
    hosting: bool,
) {
    crate::probe::session(net, hosting);
    let on = net.is_some_and(|n| n.chunk_diag().is_enabled());
    if game.chunk_diag_enabled() != on {
        game.set_chunk_diag_enabled(on);
    }
}

/// 在真正提交网格之后，把本帧的阶段变化和卸载一起交给现场记录。
pub(super) fn sync_chunk_diag(
    game: &mut VoxelGame,
    net: Option<&mw_net::NetSession>,
    meshes: &[mw_scene::voxel::ChunkMesh],
) {
    let Some(diag) = net.map(mw_net::NetSession::chunk_diag) else {
        return;
    };
    if !game.chunk_diag_enabled() {
        return;
    }
    diag.set_radii(
        game.view_distance().max(0) as u32,
        game.vertical_view().max(0) as u32,
    );
    if !meshes.is_empty() {
        let keys: Vec<_> = meshes.iter().map(|m| m.key).collect();
        game.mark_chunks_uploaded(&keys);
    }
    let updates: Vec<_> = game
        .drain_chunk_diag_events()
        .into_iter()
        .map(|ev| match ev {
            mw_stream::StreamDiagEvent::Stage(pos, st) => (pos, Some(map_stream_stage(st))),
            mw_stream::StreamDiagEvent::Removed(pos) => (pos, None),
        })
        .collect();
    diag.apply_updates(&updates);
}

const fn map_stream_stage(st: mw_stream::StreamChunkStage) -> mw_net::optrace::chunks::ChunkStage {
    use mw_net::optrace::chunks::ChunkStage as Net;
    use mw_stream::StreamChunkStage as Stream;
    match st {
        Stream::Unrequested => Net::Unrequested,
        Stream::Requested => Net::Requested,
        Stream::Generating => Net::Generating,
        Stream::Received => Net::Received,
        Stream::WaitLight => Net::WaitLight,
        Stream::WaitMesh => Net::WaitMesh,
        Stream::WaitUpload => Net::WaitUpload,
        Stream::Shown => Net::Shown,
    }
}
