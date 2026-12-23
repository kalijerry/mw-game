//! 一张地图在屏幕上的投影：世界 `(x, z)` 换成屏幕点，以及点在不在图里。
//!
//! 小地图和全屏地图的各个图层只经它取位置；圆形裁剪、旋转、缩放都收在这里，图层不用跟着改。

use egui::{Pos2, Rect, Vec2};
use std::f32::consts::TAU;

/// 圆形地图的边用多少段直线围。
const ROUND_EDGES: usize = 64;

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
    pub per_block: f32,
    /// 整张图在屏幕上顺时针转了多少弧度；北在上时为 0。
    turn: f32,
    round: bool,
}

/// 屏幕坐标里把向量顺时针转 `angle`。
pub(super) fn rotate(v: Vec2, angle: f32) -> Vec2 {
    let (s, c) = angle.sin_cos();
    egui::vec2(v.x * c - v.y * s, v.x * s + v.y * c)
}

impl MapView {
    /// `center` 画在 `origin`，每格 `per_block` 点，图占 `rect`，北在上的方图。
    pub fn new(center: (f64, f64), y: f64, rect: Rect, origin: Pos2, per_block: f32) -> Self {
        Self {
            center,
            y,
            rect,
            origin,
            per_block,
            turn: 0.,
            round: false,
        }
    }

    /// 换成转过 `turn` 弧度、圆或方的图。
    pub fn shaped(mut self, turn: f32, round: bool) -> Self {
        (self.turn, self.round) = (turn, round);
        self
    }

    /// 世界 `(x, z)` 在屏幕上的点，可能落在图外。
    pub fn place(&self, x: f64, z: f64) -> Pos2 {
        let d = egui::vec2((x - self.center.0) as f32, (z - self.center.1) as f32);
        self.origin + rotate(d * self.per_block, self.turn)
    }

    /// 世界里的朝向（0 朝北，顺时针）在这张图上指向哪。
    pub fn heading(&self, yaw: f32) -> f32 {
        yaw + self.turn
    }

    /// 整张图转过的角度。
    pub fn turn(&self) -> f32 {
        self.turn
    }

    /// 从图中心沿屏幕上的方向 `heading` 走到边上的点。
    pub fn edge(&self, heading: f32) -> Pos2 {
        let v = egui::vec2(heading.sin(), -heading.cos());
        let half = self.rect.width() / 2.;
        let k = if self.round {
            half
        } else {
            half / v.x.abs().max(v.y.abs())
        };
        self.rect.center() + v * k
    }

    /// 图的边界，屏幕上顺时针的凸多边形。
    pub fn outline(&self) -> Vec<Pos2> {
        let r = self.rect;
        if !self.round {
            return vec![
                r.left_top(),
                r.right_top(),
                r.right_bottom(),
                r.left_bottom(),
            ];
        }
        (0..ROUND_EDGES)
            .map(|i| self.edge(i as f32 / ROUND_EDGES as f32 * TAU))
            .collect()
    }

    /// 屏幕点 `at` 是否在图里，且离边至少 `margin` 点。
    pub fn visible(&self, at: Pos2, margin: f32) -> bool {
        if self.round {
            (at - self.rect.center()).length() <= self.rect.width() / 2. - margin
        } else {
            self.rect.shrink(margin).contains(at)
        }
    }

    /// 线段落在图里的那一截。
    pub fn clip(&self, a: Pos2, b: Pos2) -> Option<[Pos2; 2]> {
        let edges = self.outline();
        let d = b - a;
        let (mut from, mut to) = (0.0_f32, 1.0_f32);
        for (i, &p) in edges.iter().enumerate() {
            let q = edges[(i + 1) % edges.len()];
            let inward = egui::vec2(p.y - q.y, q.x - p.x);
            let along = inward.dot(d);
            let room = inward.dot(a - p);
            if along.abs() < 1e-6 {
                if room < 0. {
                    return None;
                }
            } else if along > 0. {
                from = from.max(-room / along);
            } else {
                to = to.min(-room / along);
            }
        }
        (from < to).then(|| [a + d * from, a + d * to])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::FRAC_PI_2;

    fn view() -> MapView {
        let rect = Rect::from_min_size(Pos2::new(10., 20.), egui::vec2(100., 100.));
        MapView::new((5., -7.), 0., rect, rect.center(), 2.)
    }

    #[test]
    fn facing_east_puts_east_on_top_when_the_map_turns() {
        let v = view();
        assert_eq!(v.place(5., -7.), v.rect.center());
        assert_eq!(v.place(15., -7.), v.rect.center() + egui::vec2(20., 0.));
        let east = v.shaped(-FRAC_PI_2, false).place(15., -7.);
        assert!((east - (v.rect.center() - egui::vec2(0., 20.))).length() < 0.01);
    }

    #[test]
    fn a_round_map_cuts_the_corners_and_clips_lines() {
        let v = view();
        let corner = v.rect.min + egui::vec2(3., 3.);
        assert!(v.visible(corner, 0.));
        let round = v.shaped(0., true);
        assert!(!round.visible(corner, 0.));
        let y = v.rect.center().y;
        let [a, b] = round.clip(Pos2::new(-100., y), Pos2::new(300., y)).unwrap();
        assert!((a.x - v.rect.left()).abs() < 0.1 && (b.x - v.rect.right()).abs() < 0.1);
        assert!(v.clip(Pos2::new(0., 0.), Pos2::new(300., 0.)).is_none());
    }
}
