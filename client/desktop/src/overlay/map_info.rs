//! 小地图下方的信息栏。坐标、时间和群系眼下由 `status_draw` 画。

use super::hud::HudInfo;
use super::theme_bridge::HudPalette;
use super::Overlay;
use egui::{Painter, Pos2};

impl Overlay {
    /// 从 `top`（水平居中）往下排，返回用掉的底边。
    pub(super) fn draw_map_info(
        &self,
        _p: &Painter,
        _pal: &HudPalette,
        _info: &HudInfo,
        top: Pos2,
    ) -> f32 {
        top.y - 4.
    }
}
