//! 从 `title` 拆出：`draw`。

use super::*;

impl TitleScene {
    pub(super) fn draw(&mut self, events: &ActiveEventLoop) -> Result<Option<Launch>, String> {
        let size = self.shell.window.inner_size();
        if self.shell.pacer.hidden() || size.width == 0 || size.height == 0 {
            return Ok(None);
        }
        if let Some(id) = self.trial.take() {
            return Ok(Some(Launch::Trial(id)));
        }
        let now = Instant::now();
        self.poll_worlds();
        self.poll_landscapes();
        self.tick_sfx();
        self.listen_lan();
        let seconds = self.start.elapsed().as_secs_f32();
        let ctx = self.shell.gui.egui_ctx().clone();
        let raw = self.take_egui_input();
        let mut pad_events = self.poll_pad_events();
        let mut launch = None;
        let mut list = DrawList::default();
        let mut scale = self.scale;
        let mut bg_mode = TitleBackgroundMode::StaticFallback;

        let full = ctx.run_ui(raw, |root| {
            if let Some(room) = &mut self.fitting {
                let closed = room.show(root, storage::save_outfit);
                let ime = !closed && root.ctx().egui_wants_keyboard_input();
                if self.ime != ime {
                    self.shell.window.set_ime_allowed(ime);
                    self.ime = ime;
                }
                if closed {
                    self.fitting = None;
                }
                return;
            }
            let c = root.ctx();
            let rect = c.content_rect();
            let points = (rect.width(), rect.height());
            scale = mw_ui::effective_scale(self.title.settings().gui_scale, points);
            if points != self.points || scale != self.scale {
                (self.points, self.scale) = (points, scale);
                self.translator.set_scale(scale);
                self.title.set_size((points.0 / scale, points.1 / scale));
            }
            let view = (points.0 / scale, points.1 / scale);
            let (input, time) = c.input(|i| (i.events.clone(), i.time));
            let typing = self.title.is_text_editing();
            for ev in self
                .translator
                .translate(&input, time, typing)
                .into_iter()
                .chain(std::mem::take(&mut pad_events))
            {
                if self.fitting.is_some() {
                    break;
                }
                let was_listening = self.title.listening_key();
                let settings = self.title.settings();
                let previous_device = (settings.graphics_backend, settings.lamp_ray_query);
                let actions = self.title.event(&ev);
                if was_listening
                    && !self.title.listening_key()
                    && actions
                        .iter()
                        .any(|a| matches!(a, TitleAction::SettingsChanged(_)))
                {
                    self.save_title_settings();
                }
                for action in actions {
                    if self.launched || launch.is_some() {
                        break;
                    }
                    match action {
                        TitleAction::CreateWorld {
                            seed_text,
                            profile,
                            creative,
                            flat,
                            packs,
                            edition,
                            gamerules,
                            world_options,
                        } => {
                            match create::launch(
                                &seed_text,
                                profile,
                                creative,
                                flat,
                                packs,
                                edition,
                                (gamerules, world_options),
                            ) {
                                Ok(new) => launch = Some(new),
                                Err(msg) => self.push_toast(msg, NoticeLevel::Error),
                            }
                        }
                        TitleAction::ReloadLandscapes => {
                            if self.landscapes.is_none() {
                                self.landscapes = create::scan(&mut self.title);
                            }
                        }
                        TitleAction::Continue => launch = Some(Launch::Continue),
                        TitleAction::OpenWorld { slug } => launch = self.open_world(&slug),
                        join @ TitleAction::ConnectServer { .. } => launch = self.join(join),
                        TitleAction::FittingRoom => {
                            self.fitting = Some(crate::fitting::Window::enter());
                        }
                        TitleAction::PerfTest => {
                            self.save_title_settings();
                            launch = Some(Launch::Perf);
                        }
                        TitleAction::SettingsDone(s) => {
                            self.sync_sfx_settings(&s);
                            self.save_title_settings();
                        }
                        TitleAction::SettingsChanged(s) => {
                            storage::sync_locale(&s.locale);
                            self.sync_sfx_settings(&s);
                            self.shell.sfx.preview_slider_change(&s);
                            // 玩家可能直接关闭窗口重启，不再经过“完成”。
                            if (s.graphics_backend, s.lamp_ray_query) != previous_device {
                                self.save_title_settings();
                            }
                        }
                        TitleAction::PreviewSound { id, channel } => {
                            let notice = self.shell.sfx.preview_sound(&id, channel);
                            self.title.set_sound_mute_notice(notice);
                        }
                        TitleAction::DismissCrashBanner { file_name } => {
                            if let Err(e) = crate::diag::acknowledge_crash(&file_name) {
                                let msg = mw_ui::i18n::tr_args(
                                    "desk.title.crash_ack_failed",
                                    &[("error", &e.to_string())],
                                );
                                crate::diag::log(mw_telemetry::Level::Warn, "title", &msg);
                                eprintln!("{msg}");
                                self.push_toast(msg, NoticeLevel::Warning);
                            }
                        }
                        // 同游戏内：宿主侧还没接上。
                        TitleAction::ShaderPack(action) => {
                            if let Some(state) = self.shell.gpu.shader_packs(Some(action)) {
                                self.title.update_shader_packs(state);
                            }
                        }
                        TitleAction::Exit => events.exit(),
                        TitleAction::Restart => {
                            self.save_title_settings();
                            crate::restart::request();
                            events.exit();
                        }
                        other => self.manage_world(other),
                    }
                }
            }
            self.shell.sfx.play_ui_sounds(self.title.take_sounds());
            if self.title.sound_mute_open() {
                self.title.set_recent_sounds(self.shell.sfx.recent_sounds());
            }
            self.serve_keymap_request();
            let keyboard = self.title.wants_keyboard();
            let tapped = input.iter().any(|e| {
                matches!(
                    e,
                    egui::Event::Touch {
                        phase: egui::TouchPhase::End,
                        ..
                    }
                )
            });
            if keyboard != self.ime || keyboard && tapped {
                self.ime = keyboard;
                self.shell.window.set_ime_allowed(keyboard);
            }

            let reduced = self.title.settings().accessibility.reduces_motion();
            bg_mode = select_background_mode(
                self.shell.backdrop,
                self.title.settings(),
                view,
                cfg!(target_os = "android"),
            );
            if bg_mode == TitleBackgroundMode::StaticFallback {
                self.static_bg.paint(c, seconds, reduced);
            }
            self.title.draw(&mut list);
            crate::agent::ui_tree::record_draw_list(&list, scale);
            self.paint_list(c, &list, scale);
        });
        if launch.is_some() {
            self.launched = true;
            self.shell.gpu.apply_egui_textures(full.textures_delta);
            return Ok(launch);
        }

        self.render_background_frame(bg_mode, seconds, &ctx, full)?;
        self.shell.pacer.finish_frame(now, Instant::now(), 0);
        Ok(None)
    }
}
