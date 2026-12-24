//! 小地图上的路标和家。

use super::map_draw::marker;
use super::map_view::MapView;
use super::theme_bridge::HudPalette;
use super::Overlay;
use egui::Painter;

impl Overlay {
    pub(super) fn draw_waypoint_marks(&self, p: &Painter, view: &MapView, pal: &HudPalette) {
        let points = self.waypoints.list();
        let marks = points.iter().map(|w| (w.pos, pal.danger));
        let home = self.waypoints.home.map(|h| (h, pal.fluid));
        for (at, color) in marks.chain(home) {
            let c = view.place(at[0] as f64 + 0.5, at[2] as f64 + 0.5);
            if view.visible(c, 0.) {
                marker(p, c, color);
            }
        }
    }
}
