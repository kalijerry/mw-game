//! 一张地图在屏幕上的投影：世界 `(x, z)` 换成屏幕点，以及点在不在图里。
//!
//! 小地图和全屏地图的各个图层只经它取位置；以后的圆形裁剪、旋转、缩放都收在这里，图层不用跟着改。

use egui::{Pos2, Rect};

/// 一帧里一张地图的投影。
#[derive(Clone, Copy, Debug)]
pub(crate) struct MapView {
    /// 画面中心对着的世界 `(x, z)`。
    pub center: (f64, f64),
    /// 玩家脚下的高度，图层用它筛掉上下差太远的东西。
    pub y: f64,
    /// 地图在屏幕上占的矩形，点。
    pub rect: Rect,
    /// 世界中心落在屏幕上的点。
    origin: Pos2,
    /// 一格画成几个屏幕点。
    per_block: f32,
}

impl MapView {
    /// `center` 画在 `origin`，每格 `per_block` 点，图占 `rect`。
    pub fn new(center: (f64, f64), y: f64, rect: Rect, origin: Pos2, per_block: f32) -> Self {
        Self {
            center,
            y,
            rect,
            origin,
            per_block,
        }
    }

    /// 世界 `(x, z)` 在屏幕上的点，可能落在图外。
    pub fn place(&self, x: f64, z: f64) -> Pos2 {
        self.origin
            + egui::vec2(
                (x - self.center.0) as f32 * self.per_block,
                (z - self.center.1) as f32 * self.per_block,
            )
    }

    /// 屏幕点 `at` 是否在图里，且离边至少 `margin` 点。
    pub fn visible(&self, at: Pos2, margin: f32) -> bool {
        self.rect.shrink(margin).contains(at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_center_lands_on_the_origin() {
        let rect = Rect::from_min_size(Pos2::new(10., 20.), egui::vec2(100., 100.));
        let view = MapView::new((5., -7.), 0., rect, rect.center(), 2.);
        assert_eq!(view.place(5., -7.), rect.center());
        let at = view.place(9., -1.);
        assert!(view.visible(at, 1.));
        assert!(!view.visible(view.place(100., -7.), 0.));
    }
}
