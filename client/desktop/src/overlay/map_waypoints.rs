//! 大小地图上的路标与家：画标记；大地图上挤在一起的名字只留放得下的，并认出鼠标指着哪几个。

use super::map_draw::{death_marker, local_marker, marker, pos, PIXEL};
use super::map_view::MapView;
use super::theme_bridge::HudPalette;
use super::Overlay;
use egui::text::{LayoutJob, TextWrapping};
use egui::{Color32, FontId, Painter, Pos2, Rect};
use mw_map::Viewport;
use mw_mod_waypoints::Mark;
use mw_ui::i18n::tr;

/// 鼠标离标记多近算指着它，点。
const REACH: f32 = 10.;
/// 每区块水平格数。
const CHUNK_BLOCKS: f64 = 16.;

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

fn draw_mark_icon(p: &Painter, c: Pos2, color: Color32, death: bool, global: bool) {
    if death {
        death_marker(p, c, color);
    } else if !global {
        local_marker(p, c, color);
    } else {
        marker(p, c, color);
    }
}

/// 名字与图标中心的水平间隔，含底色与文字之间的留白。
const OFFSET: f32 = 8.;
const PAD: f32 = 2.;

/// 两侧有空间时优先向右写，贴边时换侧。避让范围包括名字底色。
fn label_rect(rect: Rect, center: Pos2, size: egui::Vec2, taken: &[Rect]) -> Option<Rect> {
    let top =
        (center.y - 2. - size.y / 2.).clamp(rect.top(), (rect.bottom() - size.y).max(rect.top()));
    let width = size.x + PAD * 2.;
    [center.x + OFFSET - PAD, center.x - OFFSET + PAD - width]
        .into_iter()
        .map(|x| Rect::from_min_size(egui::pos2(x, top), egui::vec2(width, size.y)))
        .find(|spot| {
            rect.contains_rect(*spot) && !taken.iter().any(|other| other.intersects(*spot))
        })
}

/// 只扣除与标签同高的面板，保留面板下方的地图宽度。
fn free_band(mut map: Rect, c: Pos2, height: f32, panels: &[Rect]) -> Rect {
    let mid = map.center().x;
    for panel in panels {
        if c.y + height / 2. < panel.top() || c.y - height / 2. - 2. > panel.bottom() {
            continue;
        }
        if panel.center().x >= mid {
            map.max.x = map.max.x.min(panel.left() - 1.);
        } else {
            map.min.x = map.min.x.max(panel.right() + 1.);
        }
    }
    map
}

impl Overlay {
    /// 全局路标始终可见；局部路标仅在玩家渲染距离内可见。
    pub(super) fn in_scope_range(&self, m: &Mark, player: (f64, f64)) -> bool {
        if m.global {
            return true;
        }
        let max_blocks = f64::from(self.render_distance_chunks) * CHUNK_BLOCKS;
        let dx = m.pos[0] as f64 + 0.5 - player.0;
        let dz = m.pos[2] as f64 + 0.5 - player.1;
        dx.hypot(dz) <= max_blocks
    }

    /// 按图例开关、分组筛选与局部/全局范围，这个路标现在画不画在地图上。
    fn on_map(&self, m: &Mark, player: (f64, f64)) -> bool {
        !self.limits.no_waypoints
            && m.enabled
            && self.group_matches(m)
            && self.in_scope_range(m, player)
            && if m.death {
                self.map.show_deaths
            } else {
                self.map.show_waypoints
            }
    }

    /// 离 `at`（屏幕点）够近的已画路标名，近的在前。
    pub(super) fn marks_near(
        &self,
        at: Pos2,
        view: &Viewport,
        rect: Rect,
        player: (f64, f64),
    ) -> Vec<String> {
        let mut near: Vec<(f32, String)> = self
            .waypoints
            .marks()
            .into_iter()
            .filter(|m| self.on_map(m, player))
            .map(|m| {
                let gap = center(m.pos, view, rect).distance(at);
                (gap, m.name)
            })
            .filter(|(d, _)| *d <= REACH)
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        near.into_iter().map(|(_, name)| name).collect()
    }

    /// 画路标和家。名字互相压住时优先写鼠标指着的那个。
    pub(super) fn draw_full_waypoints(
        &self,
        p: &Painter,
        view: &Viewport,
        rect: Rect,
        player: (f64, f64),
        pal: &HudPalette,
    ) {
        let mut shown: Vec<(Pos2, Color32, bool, bool, String)> = self
            .waypoints
            .marks()
            .into_iter()
            .filter(|m| self.on_map(m, player))
            .map(|m| {
                let color = mark_color(m.color, m.death, pal);
                (center(m.pos, view, rect), color, m.death, m.global, m.name)
            })
            .collect();
        if let Some(h) = self
            .waypoints
            .home
            .filter(|_| self.map.show_waypoints && self.map.group_filter.is_none())
        {
            shown.push((
                center(h, view, rect),
                pal.fluid,
                false,
                true,
                tr("desk.map.home"),
            ));
        }
        shown.retain(|(c, ..)| rect.contains(*c));
        for (c, color, death, global, _) in &shown {
            draw_mark_icon(p, *c, *color, *death, *global);
        }
        let hover = self.map.hover.map(|(x, y)| Pos2::new(x, y));
        let over = |c: Pos2| hover.is_some_and(|h| h.distance_sq(c) <= REACH * REACH);
        // 距离最近的悬停标记先占位，其余保留原顺序。
        if let Some(h) = hover {
            let distance = |c: Pos2| {
                if over(c) {
                    c.distance_sq(h)
                } else {
                    f32::INFINITY
                }
            };
            shown.sort_by(|a, b| distance(a.0).total_cmp(&distance(b.0)));
        }
        let mut taken: Vec<_> = self
            .sidebar_rect(rect)
            .into_iter()
            .chain(self.claims_drawer_rect(rect))
            .collect();
        let panels = taken.len();
        for (c, color, _, _, name) in &shown {
            let font = FontId::proportional(13.5);
            let mut galley = p.layout_no_wrap(name.clone(), font.clone(), Color32::WHITE);
            let mut spot = label_rect(rect, *c, galley.size(), &taken);
            // 悬停时再试面板边缘，在可用的宽度内省略过长的名字。
            if spot.is_none() && over(*c) {
                let h = galley.size().y;
                let band = free_band(rect, *c, h, &taken[..panels]);
                // 标记可能落在面板外侧的窄缝，名字放在面板朝地图中心的一边。
                let x = c.x.max(band.left()).min(band.right());
                let room = (band.right() - x).max(x - band.left()) - OFFSET - PAD;
                if room < galley.size().x && room > 0. {
                    let mut job = LayoutJob::simple_singleline(name.clone(), font, Color32::WHITE);
                    job.wrap = TextWrapping::truncate_at_width(room.floor());
                    galley = p.layout_job(job);
                }
                spot = label_rect(band, egui::pos2(x, c.y), galley.size(), &taken);
                if spot.is_none() {
                    let near = *c + egui::vec2(0., h + 4.);
                    spot = label_rect(rect, near, galley.size(), &taken);
                }
            }
            let Some(spot) = spot else { continue };
            taken.push(spot);
            p.rect_filled(spot, 0., Color32::from_black_alpha(192));
            if over(*c) {
                p.line_segment([spot.left_bottom(), spot.right_bottom()], (1., *color));
            }
            p.galley(spot.min + egui::vec2(PAD, 0.), galley, Color32::WHITE);
        }
    }

    /// 小地图那一层：只画标记。
    pub(super) fn draw_waypoint_marks(&self, p: &Painter, view: &MapView, pal: &HudPalette) {
        if self.limits.no_waypoints {
            return;
        }
        let points = self.waypoints.marks();
        let marks = points
            .iter()
            .filter(|w| self.on_map(w, view.center))
            .map(|w| {
                // 没换过色的照旧画红；死亡点与局部路标由形状区分。
                let color = match w.color {
                    7 => pal.danger,
                    c => mark_color(c, w.death, pal),
                };
                (w.pos, color, w.death, w.global)
            });
        let home = self
            .waypoints
            .home
            .filter(|_| self.map.show_waypoints && self.map.group_filter.is_none())
            .map(|h| (h, pal.fluid, false, true));
        let bottleneck = self
            .bottleneck_pin()
            .map(|(at, _)| (at, pal.danger, false, true));
        for (at, color, death, global) in marks.chain(home).chain(bottleneck) {
            let c = view.place(at[0] as f64 + 0.5, at[2] as f64 + 0.5);
            if view.visible(c, 0.) {
                draw_mark_icon(p, c, color, death, global);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{pos2, vec2};

    #[test]
    fn edge_labels_stay_inside_the_map() {
        let map = Rect::from_min_max(pos2(30., 40.), pos2(330., 220.));
        for x in [35., 325.] {
            for y in [40., 130., 220.] {
                let tag = label_rect(map, pos2(x, y), vec2(90., 16.), &[]).unwrap();
                assert!(map.contains_rect(tag));
                assert!(if x < map.center().x {
                    tag.left() > x
                } else {
                    tag.right() < x
                });
            }
        }
    }

    #[test]
    fn a_label_beside_the_toolbar_moves_to_the_left() {
        let map = Rect::from_min_max(pos2(36., 36.), pos2(604., 294.));
        let panel = Rect::from_min_max(pos2(400., 44.), pos2(596., 286.));
        let c = pos2(390., 130.);
        let tag = label_rect(map, c, vec2(80., 16.), &[panel]).unwrap();
        assert!(tag.right() < c.x);
        for x in [390., 600.] {
            let band = free_band(map, pos2(x, c.y), 16., &[panel]);
            assert_eq!(band.right(), 399.);
        }
    }

    #[test]
    fn nearby_markers_cannot_overpaint_the_hovered_label() {
        let map = Rect::from_min_size(Pos2::ZERO, vec2(360., 180.));
        let tag = |x, taken: &[Rect]| label_rect(map, pos2(x, 90.), vec2(80., 16.), taken);
        let hovered = tag(180., &[]).unwrap();
        assert_eq!(hovered.left(), 186.);
        let nearby = tag(181., &[hovered]).unwrap();
        assert!(nearby.right() < hovered.left());
        assert!(tag(182., &[hovered, nearby]).is_none());
    }
}
