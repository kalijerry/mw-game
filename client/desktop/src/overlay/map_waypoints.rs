//! 大小地图上的路标与家：画标记；大地图上挤在一起的名字只留放得下的，并认出鼠标指着哪几个。

use super::map_draw::{marker, pos, PIXEL};
use super::map_view::MapView;
use super::theme_bridge::HudPalette;
use super::Overlay;
use egui::{Color32, FontId, Painter, Pos2, Rect};
use mw_map::Viewport;
use mw_mod_waypoints::Mark;
use mw_ui::i18n::tr;

/// 鼠标离标记多近算指着它，点。
const REACH: f32 = 10.;

/// 颜色编号对应的标记色；默认色（白，7）沿用路标黄，死亡点默认红。
pub(super) fn mark_color(color: u8, death: bool, pal: &HudPalette) -> Color32 {
    match color {
        0 => Color32::from_rgb(0xe0, 0x45, 0x3c),
        1 => Color32::from_rgb(0xf0, 0x8a, 0x24),
        2 => Color32::from_rgb(0xf5, 0xe0, 0x3a),
        3 => Color32::from_rgb(0x4c, 0xc2, 0x4a),
        4 => Color32::from_rgb(0x36, 0xc9, 0xc9),
        5 => Color32::from_rgb(0x45, 0x7b, 0xf0),
        6 => Color32::from_rgb(0xa8, 0x5c, 0xe0),
        _ if death => pal.danger,
        _ => pal.power,
    }
}

fn center(at: [mw_world::Coord; 3], view: &Viewport, rect: Rect) -> Pos2 {
    pos(
        at[0] as f64 + 0.5,
        at[2] as f64 + 0.5,
        view,
        rect.min,
        PIXEL,
    )
}

impl Overlay {
    /// 按图例开关，这个路标现在画不画在地图上。
    fn on_map(&self, m: &Mark) -> bool {
        !self.limits.no_waypoints
            && m.enabled
            && if m.death {
                self.map.show_deaths
            } else {
                self.map.show_waypoints
            }
    }

    /// 离 `at`（屏幕点）够近的已画路标名，近的在前。
    pub(super) fn marks_near(&self, at: Pos2, view: &Viewport, rect: Rect) -> Vec<String> {
        let mut near: Vec<(f32, String)> = self
            .waypoints
            .marks()
            .into_iter()
            .filter(|m| self.on_map(m))
            .map(|m| {
                let gap = center(m.pos, view, rect).distance(at);
                (gap, m.name)
            })
            .filter(|(d, _)| *d <= REACH)
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        near.into_iter().map(|(_, name)| name).collect()
    }

    /// 画路标和家。名字互相压住时只写放得下的，鼠标指着的那个一定写。
    pub(super) fn draw_full_waypoints(
        &self,
        p: &Painter,
        view: &Viewport,
        rect: Rect,
        pal: &HudPalette,
    ) {
        let mut shown: Vec<(Pos2, Color32, String)> = self
            .waypoints
            .marks()
            .into_iter()
            .filter(|m| self.on_map(m))
            .map(|m| {
                let color = mark_color(m.color, m.death, pal);
                (center(m.pos, view, rect), color, m.name)
            })
            .collect();
        if let Some(h) = self.waypoints.home.filter(|_| self.map.show_waypoints) {
            shown.push((center(h, view, rect), pal.fluid, tr("desk.map.home")));
        }
        shown.retain(|(c, ..)| rect.contains(*c));
        for (c, color, _) in &shown {
            marker(p, *c, *color);
        }
        let hover = self.map.hover.map(|(x, y)| Pos2::new(x, y));
        let over = |c: Pos2| hover.is_some_and(|h| h.distance(c) <= REACH);
        // 指着的先占位。
        shown.sort_by_key(|(c, ..)| !over(*c));
        let mut taken: Vec<Rect> = Vec::new();
        for (c, color, name) in &shown {
            let galley = p.layout_no_wrap(name.clone(), FontId::proportional(13.5), Color32::WHITE);
            let size = galley.size();
            let spot = Rect::from_min_size(*c + egui::vec2(8., -2. - size.y / 2.), size);
            if taken.iter().any(|t| t.intersects(spot)) {
                continue;
            }
            taken.push(spot);
            let back = if over(*c) { *color } else { Color32::BLACK };
            p.rect_filled(
                spot.expand2(egui::vec2(2., 0.)),
                0.,
                back.gamma_multiply(0.6),
            );
            p.galley(spot.min, galley, Color32::WHITE);
        }
    }

    /// 小地图那一层：只画标记。
    pub(super) fn draw_waypoint_marks(&self, p: &Painter, view: &MapView, pal: &HudPalette) {
        if self.limits.no_waypoints {
            return;
        }
        let points = self.waypoints.marks();
        let marks = points.iter().filter(|w| w.enabled).map(|w| {
            // 没换过色的照旧画红。
            let color = match w.color {
                7 => pal.danger,
                c => mark_color(c, w.death, pal),
            };
            (w.pos, color)
        });
        let home = self.waypoints.home.map(|h| (h, pal.fluid));
        for (at, color) in marks.chain(home) {
            let c = view.place(at[0] as f64 + 0.5, at[2] as f64 + 0.5);
            if view.visible(c, 0.) {
                marker(p, c, color);
            }
        }
    }
}
