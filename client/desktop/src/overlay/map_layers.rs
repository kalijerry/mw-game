//! 小地图上叠在地形之上的图层，按固定顺序画：生物和玩家在下，路标在上。
//! 每层一个方法、各在自己的文件里，只拿投影 [`MapView`] 取位置。

use super::map_view::MapView;
use super::theme_bridge::HudPalette;
use super::Overlay;
use egui::Painter;

impl Overlay {
    pub(super) fn draw_map_layers(&self, p: &Painter, view: &MapView, pal: &HudPalette) {
        self.dots.draw(p, view);
        self.draw_waypoint_marks(p, view, pal);
    }
}
