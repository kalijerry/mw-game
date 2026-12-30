//! 左下角状态微胶囊：统一 `HudPalette` 令牌与等宽数字。右上角的信息栏见 `map_info`。

use super::hud::HudInfo;
use super::stage::{from_layout, to_layout};
use super::theme_bridge::{paint_hud_skin, semibold_font, HudPalette};
use super::Overlay;
use egui::{Color32, Painter, Pos2, Rect, Stroke};
use mw_hudlayout::{Layer, Shift, Stage};
use mw_player::CruiseLimit;
use mw_ui::i18n::{tr, tr_args};

impl Overlay {
    /// 左下角语义微胶囊状态组（模式/飞行/疾跑/饥饿告警/速度倍率/巡航限速）。
    pub(super) fn draw_status(
        &self,
        p: &Painter,
        stage: &mut Stage,
        pal: &HudPalette,
        info: &HudInfo,
    ) {
        if let Some(model) = &info.vehicle_hud {
            let _ = self.draw_vehicle_hud(p, stage, pal, model);
        } else {
            let _ = self.draw_dash(p, stage, pal, &info.dash);
        }
        let screen = from_layout(stage.screen());
        let mode = self.death_ui.mode.get();
        let (mode_label, mode_color) = match mode {
            crate::survival::Mode::Adventure => (tr("play.mode.adventure"), pal.power),
            crate::survival::Mode::Spectator => (tr("play.mode.spectator"), pal.fluid),
            crate::survival::Mode::Creative => (tr("desk.hud.mode_creative"), pal.accent),
            crate::survival::Mode::Survival if info.creative => {
                (tr("desk.hud.mode_creative"), pal.accent)
            }
            crate::survival::Mode::Survival => (tr("desk.hud.mode_survival"), pal.text_primary),
        };
        let mut pills: Vec<(String, Color32)> = vec![(mode_label, mode_color)];
        if self.death_ui.hardcore.get() {
            pills.push((tr("desk.vitals.hardcore_badge"), pal.danger));
        }
        if mode == crate::survival::Mode::Spectator {
            let pct = self.death_ui.spectator_speed_pct.get();
            pills.push((
                tr_args("desk.spectator.speed", &[("speed", &pct.to_string())]),
                pal.fluid,
            ));
            if let Some(name) = self.death_ui.spectate_name.borrow().as_deref() {
                pills.push((
                    tr_args("desk.spectator.possess", &[("name", name)]),
                    pal.accent,
                ));
            }
        }
        if info.flying {
            pills.push((tr("desk.hud.flying"), pal.process));
        }
        if info.sprinting {
            pills.push((tr("desk.hud.sprinting"), pal.logistics));
        }
        if let Some(h) = info.hunger.as_ref().filter(|h| h.max > 0) {
            if h.bar == 0 {
                pills.push((tr("desk.hud.starving"), pal.danger));
            } else if h.bar <= 6 {
                pills.push((tr("desk.hud.hungry_no_sprint"), pal.power));
            }
            if h.eating > 0.0 {
                pills.push((tr("desk.hud.eating"), pal.accent));
            }
        }
        if (info.speed_scale - 1.).abs() > 1e-3 {
            pills.push((
                tr_args(
                    "desk.hud.speed_scale",
                    &[("scale", &info.speed_scale.to_string())],
                ),
                pal.process,
            ));
        }
        if let Some((speed, auto, limit)) = info.cruise {
            let key = if auto {
                "desk.hud.cruise_auto"
            } else {
                "desk.hud.cruise"
            };
            pills.push((
                tr_args(key, &[("speed", &format!("{speed:.0}"))]),
                pal.process,
            ));
            match limit {
                Some(CruiseLimit::Loading) => {
                    pills.push((tr("desk.hud.cruise_loading"), pal.power))
                }
                Some(CruiseLimit::Obstacle) => {
                    pills.push((tr("desk.hud.cruise_obstacle"), pal.danger))
                }
                None => {}
            }
        }

        let gap = 4.0;
        let pad_x = 7.0;
        let pad_y = 2.5;
        let galleys: Vec<_> = pills
            .into_iter()
            .map(|(txt, c)| (p.layout_no_wrap(txt, semibold_font(p.ctx(), 12.0), c), c))
            .collect();
        let total_w: f32 = galleys
            .iter()
            .map(|(g, _)| g.size().x + pad_x * 2.0)
            .sum::<f32>()
            + gap * (galleys.len().saturating_sub(1) as f32);
        let h = galleys
            .iter()
            .map(|(g, _)| g.size().y)
            .fold(14.0_f32, f32::max)
            + pad_y * 2.0;
        let want = Rect::from_min_size(
            Pos2::new(screen.left() + 12.0, screen.bottom() - 12.0 - h),
            egui::vec2(total_w, h),
        );
        let placed = from_layout(stage.place("status", Layer::Info, to_layout(want), Shift::Up));
        let mut x = placed.left();
        for (g, c) in galleys {
            let pw = g.size().x + pad_x * 2.0;
            let pill = Rect::from_min_size(Pos2::new(x, placed.top()), egui::vec2(pw, h));
            paint_hud_skin(
                p,
                pill,
                pal,
                info.skin.as_deref(),
                "panel_hud",
                pal.r1,
                None,
            );
            p.rect_stroke(
                pill,
                pal.r1,
                Stroke::new(1.0, c.gamma_multiply(0.35)),
                egui::StrokeKind::Inside,
            );
            p.galley(Pos2::new(pill.left() + pad_x, pill.top() + pad_y), g, c);
            x = pill.right() + gap;
        }
    }
}
