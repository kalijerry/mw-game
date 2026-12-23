//! 准星下方的飞行速度条（统一 `surface.hud` 样式、等宽刻度与 `func.process` 滑点高亮）。

use super::dial::{speed_at, spot_of, MARKS};
use super::stage::{from_layout, to_layout};
use super::theme_bridge::{mono_font, paint_hud_panel, semibold_font, HudPalette};
use super::Overlay;
use egui::{pos2, vec2, Align2, FontId, Painter, Rect, Stroke};
use mw_hudlayout::{Layer, Shift, Stage};
use mw_ui::i18n::{tr, tr_args};

const WIDTH: f32 = 420.0;

impl Overlay {
    pub(super) fn draw_speed_dial(&self, p: &Painter, stage: &mut Stage, pal: &HudPalette) {
        let Some(spot) = self.speed_dial else { return };
        let screen = from_layout(stage.screen());
        let width = WIDTH.min((screen.width() - 48.0).max(120.0));
        let want = Rect::from_center_size(
            pos2(screen.center().x, screen.center().y + 92.0),
            vec2(width + 32.0, 102.0),
        );
        let back =
            from_layout(stage.place("speed_dial", Layer::Info, to_layout(want), Shift::Down));
        paint_hud_panel(p, back, pal, pal.r2, Some(pal.process));

        let mid = back.center();
        let left = mid.x - width * 0.5;
        let speed = speed_at(spot);
        let title = if speed <= 0.0 {
            tr("desk.hud.dial_auto")
        } else {
            tr_args("desk.hud.dial_speed", &[("speed", &format!("{speed:.0}"))])
        };
        p.text(
            pos2(mid.x, back.top() + 20.0),
            Align2::CENTER_CENTER,
            title,
            semibold_font(p.ctx(), 17.0),
            pal.text_primary,
        );
        let bar = Rect::from_min_size(pos2(left, mid.y - 3.0), vec2(width, 6.0));
        p.rect_filled(bar, 2.0, pal.surface_recessed);
        let knob = if speed > 0.0 && MARKS.contains(&speed) {
            spot_of(speed)
        } else {
            spot
        };
        let at = |t: f32| left + width * t;
        let active_bar =
            Rect::from_min_size(bar.min, vec2((at(knob) - left).max(0.0), bar.height()));
        p.rect_filled(active_bar, 2.0, pal.process);

        for mark in [0.0].into_iter().chain(MARKS) {
            let x = at(spot_of(mark));
            let label = if mark > 0.0 {
                format!("{mark:.0}")
            } else {
                tr("desk.hud.dial_auto_mark")
            };
            p.circle_filled(pos2(x, mid.y), 2.5, pal.text_secondary);
            p.text(
                pos2(x, mid.y + 15.0),
                Align2::CENTER_CENTER,
                label,
                mono_font(11.0),
                pal.text_secondary,
            );
        }
        p.circle(
            pos2(at(knob), mid.y),
            8.0,
            pal.process,
            Stroke::new(1.5, pal.border_default),
        );
        p.text(
            pos2(mid.x, back.bottom() - 14.0),
            Align2::CENTER_CENTER,
            tr("desk.hud.dial_hint"),
            FontId::proportional(11.5),
            pal.text_secondary,
        );
    }
}
