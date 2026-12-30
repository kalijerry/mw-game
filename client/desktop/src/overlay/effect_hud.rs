//! 右侧状态效果图标与倒计时徽章渲染。

use super::hud::HudInfo;
use super::stage::{from_layout, to_layout};
use super::theme_bridge::{mono_font, paint_hud_skin, HudPalette};
use super::Overlay;
use egui::{Painter, Pos2, Rect, Stroke, StrokeKind};
use mw_hudlayout::{Layer, Shift, Stage};
use mw_ui::status_hud::{effect_short_name, format_effect_level, format_effect_timer};

impl Overlay {
    /// 绘制当前生效中的状态效果短名、等级与 `MM:SS` 倒计时徽章。
    pub(super) fn draw_status_effects(
        &self,
        p: &Painter,
        stage: &mut Stage,
        pal: &HudPalette,
        info: &HudInfo,
    ) {
        if info.status_effects.is_empty() {
            return;
        }
        let screen = from_layout(stage.screen());
        let chip_h = 20.0;
        let gap = 4.0;
        let pad_x = 6.0;
        let mut y = 112.0;
        for eff in info.status_effects.iter().take(8) {
            let color = if eff.negative {
                pal.danger
            } else {
                pal.logistics
            };
            let label = format!(
                "{} {} {}",
                effect_short_name(eff.code),
                format_effect_level(eff.amplifier),
                format_effect_timer(eff.remaining_ms)
            );
            let galley = p.layout_no_wrap(label, mono_font(11.5), color);
            let w = galley.size().x + pad_x * 2.0;
            let want = Rect::from_min_size(
                Pos2::new(screen.right() - 12.0 - w, y),
                egui::vec2(w, chip_h),
            );
            let placed = from_layout(stage.place(
                "status_effect",
                Layer::Info,
                to_layout(want),
                Shift::Down,
            ));
            paint_hud_skin(
                p,
                placed,
                pal,
                info.skin.as_deref(),
                "panel_hud",
                pal.r1,
                None,
            );
            p.rect_stroke(
                placed,
                pal.r1,
                Stroke::new(1.0, color.gamma_multiply(0.45)),
                StrokeKind::Inside,
            );
            p.galley(
                Pos2::new(
                    placed.left() + pad_x,
                    placed.center().y - galley.size().y * 0.5,
                ),
                galley,
                color,
            );
            y = placed.bottom() + gap;
        }
    }
}

pub(super) fn default_hotbar(screen: Rect) -> Rect {
    let h = mw_ui::hud::HOTBAR_SLOT;
    let w = 9. * h;
    Rect::from_min_size(
        Pos2::new(screen.center().x - w / 2., screen.bottom() - h - 8.),
        egui::vec2(w, h),
    )
}
