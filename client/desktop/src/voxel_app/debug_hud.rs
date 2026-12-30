//! 帧率与 F3 调试面板的文字行。

use super::Play;

impl Play {
    /// 屏幕中下方的提示。没有别的提示时，停住的时间一直显示，免得看着像死机。
    pub(super) fn notice_line(&mut self, now: std::time::Instant) -> Option<String> {
        if let Some(text) = self.notices.current(now) {
            return Some(text.to_owned());
        }
        // 通用超分测试期间常驻显示耗时。
        #[cfg(feature = "lab")]
        if let Some(wgpu) = self.gpu.as_wgpu() {
            if let Some(line) = crate::lab::upscale::line(wgpu) {
                return Some(line);
            }
        }
        let ms = self.game.global_time_ms().to_string();
        let held = self.overlay.time_hold.held();
        held.then(|| mw_ui::i18n::tr_args("desk.time_hold.line", &[("ms", &ms)]))
    }

    /// 把帧率、战斗反馈、触屏边界与 F3 面板的世界信息行交给 HUD。
    pub(super) fn finish_hud(
        &self,
        hud: &mut crate::overlay::HudInfo<'_>,
        out: &mw_play::FrameOutput,
    ) {
        use mw_ui::i18n::{tr, tr_args};
        self.show_fps(hud);
        hud.command_card_top = if self.command.active() {
            super::command::panel::crew_card_top(self.gui.egui_ctx())
        } else {
            None
        };
        hud.vehicle_hud = self.vehicle_hud_model();
        hud.dash = if hud.vehicle_hud.is_some() {
            Vec::new()
        } else {
            self.dash_lines()
        };
        hud.combat = self.game.combat_hud_view(out.target, self.hurt.hit_arc());
        hud.phase_sec = self.start.elapsed().as_secs_f32();
        if self.touch.seen() {
            let sz = self.gui.egui_ctx().content_rect().size();
            hud.touch_rects = self.touch.button_rects(glam::Vec2::new(sz.x, sz.y));
        }
        if let Some(n) = hud.notice {
            hud.toasts.push(crate::overlay::ToastView {
                text: n.to_owned(),
                level: mw_ui::NoticeLevel::Info,
                alpha: 1.0,
                offset_x: 0.0,
                count: 1,
            });
        }
        if self.overlay.time_hold.held() {
            let ms = self.game.global_time_ms().to_string();
            let frozen = mw_ui::i18n::tr_args("desk.time_hold.line", &[("ms", &ms)]);
            hud.extra.push(frozen);
        }
        // 用触屏时按钮就在屏幕上，不提示键盘按键；开着窗口时提示条会盖住窗口，也不画。
        let playing = matches!(self.vui.ui.ui.screen, mw_ui::Screen::Hud);
        hud.prompt_hint = (playing && !self.touch.seen()).then(|| {
            mw_ui::hud_hint(
                self.pad.prompt_mode(),
                &self.vui.ui.ui.settings.keys,
                &self.vui.ui.ui.settings.pad_binds,
            )
        });
        if !self.overlay.debug {
            return;
        }
        hud.extra
            .push(super::status::threads_line(&self.game, self.thread_auto));
        if let Some(vs) = self.gpu.voxel_stats() {
            hud.extra.push(super::status::render_stats_line(vs));
        }
        hud.extra.push(self.resolution_line());
        hud.extra.push(self.generation_line());
        let view = match self.overlay.view {
            mw_player::ViewMode::First => "desk.flow.view_first",
            mw_player::ViewMode::Back => "desk.flow.view_back",
            mw_player::ViewMode::Front => "desk.flow.view_front",
        };
        let view = tr(view);
        hud.extra
            .push(tr_args("desk.flow.view_line", &[("view", &view)]));
        let head = mw_player::cell_at(self.game.player().camera().eye);
        if let Some(l) = self.game.light_at(head) {
            let (sky, block) = (l.sky.to_string(), l.block.to_string());
            hud.extra.push(tr_args(
                "desk.flow.light_line",
                &[("sky", &sky), ("block", &block)],
            ));
        }
        if let Some(biome) = self.game.biome_name_at(head) {
            hud.extra
                .push(tr_args("desk.flow.biome_line", &[("biome", biome)]));
        }
        let phase_key = if self.overlay.clock.is_day() {
            "desk.hud.day"
        } else {
            "desk.hud.night"
        };
        let (weather, phase) = (self.game.weather_id(), tr(phase_key));
        hud.extra.push(tr_args(
            "desk.flow.env_line",
            &[("weather", &weather), ("phase", &phase)],
        ));
        if let Some(hit) = out.target {
            let name = self.game.block_name_at(hit.cell).unwrap_or_default();
            let c = hit.cell;
            let (x, y, z) = (c.x.to_string(), c.y.to_string(), c.z.to_string());
            let args = [("name", name.as_str()), ("x", &x), ("y", &y), ("z", &z)];
            hud.extra.push(tr_args("desk.flow.target_line", &args));
            if let Some(sig) = super::signal_probe::signal_probe_line(&self.game, c) {
                hud.extra.push(sig);
            }
        }
        if let Some(dash) = self.game.inspected_vehicle_dash() {
            if let Some(tel) = &dash.telemetry {
                hud.extra
                    .extend(super::dash::debug_vehicle_lines(dash.craft, tel));
            }
        }
        let (chunks, hitbox, centers) = (
            on(self.overlay.show_chunks),
            on(self.overlay.show_hitbox),
            on(self.overlay.show_centers),
        );
        hud.extra.push(tr_args(
            "desk.flow.debug_keys",
            &[
                ("chunks", &chunks),
                ("hitbox", &hitbox),
                ("centers", &centers),
            ],
        ));
    }
}

fn on(v: bool) -> String {
    mw_ui::i18n::tr(if v { "desk.flow.on" } else { "desk.flow.off" })
}
