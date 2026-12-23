//! 小地图下方的信息栏。

use super::hud::HudInfo;
use super::theme_bridge::{mono_font, HudPalette};
use super::Overlay;
use egui::{Align2, Painter, Pos2};

impl Overlay {
    /// 从 `top`（水平居中）往下排，返回用掉的底边。
    pub(super) fn draw_map_info(
        &self,
        p: &Painter,
        pal: &HudPalette,
        info: &HudInfo,
        top: Pos2,
    ) -> f32 {
        let at = [info.pos.x, info.pos.y, info.pos.z].map(|v| v.floor());
        let text = format!("{}, {}, {}", at[0], at[1], at[2]);
        let galley = p.layout_no_wrap(text, mono_font(12.), pal.text_primary);
        let rect = Align2::CENTER_TOP.anchor_size(top, galley.size());
        p.rect_filled(rect.expand2(egui::vec2(4., 1.)), pal.r1, pal.bg_scrim);
        p.galley(rect.min, galley, pal.text_primary);
        rect.bottom() + 1.
    }
}
