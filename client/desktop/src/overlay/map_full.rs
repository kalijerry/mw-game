//! 全屏地图：统一主题顶栏（坐标/比例尺）、可折叠右侧图例与路标工具条、指针换算与右键加路标。

use super::hud::HudInfo;
use super::map_draw::{arrow, full_rect, marker, pos, upload, PIXEL};
use super::map_view::MapView;
use super::theme_bridge::{mono_font, paint_hud_panel, HudPalette};
use super::Overlay;
use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Stroke, StrokeKind};
use mw_map::{render, Viewport};
use mw_ui::i18n::{tr, tr_args};
use mw_world::{coord, Coord};

impl Overlay {
    /// 全屏地图，盖住画面（含顶部栏与可折叠右侧图例/路标工具条）。
    pub(super) fn draw_full_map(
        &self,
        ctx: &egui::Context,
        p: &Painter,
        pal: &HudPalette,
        info: &HudInfo,
    ) {
        let screen = ctx.content_rect();
        p.rect_filled(screen, 0., pal.bg_scrim);
        let (x, y, w, h) = full_rect((screen.width(), screen.height()));
        let top_bar_h = 28.0;
        let top_y = (y - top_bar_h - 4.0).max(4.0);
        let rect = Rect::from_min_size(Pos2::new(x, y), egui::vec2(w, h));
        let size = ((w / PIXEL) as u32, (h / PIXEL) as u32);
        let center = (info.pos.x + self.map.pan.0, info.pos.z + self.map.pan.1);
        let view = Viewport::new(center, self.map.scale, size);
        {
            let mut g = self.gfx.borrow_mut();
            let key = (
                center.0.floor() as Coord,
                center.1.floor() as Coord,
                (self.map.scale * 100.) as i32,
                size.0,
                size.1,
            );
            if g.full.is_none() || g.full_dirty || g.full_key != key {
                upload(ctx, &mut g.full, "mw-map", &render(&self.cache, &view));
                (g.full_key, g.full_dirty) = (key, false);
            }
            if let Some(t) = &g.full {
                p.image(
                    t.id(),
                    rect,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.)),
                    Color32::WHITE,
                );
            }
        }
        p.rect_stroke(
            rect.expand(1.5),
            pal.r1,
            Stroke::new(1.5_f32, pal.border_default),
            StrokeKind::Outside,
        );
        let clip = p.with_clip_rect(rect);
        if self.map.show_grid && self.map.scale <= 4. {
            let (lo, hi) = (
                view.to_world(0., 0.),
                view.to_world(size.0 as f32, size.1 as f32),
            );
            let line = Stroke::new(1_f32, Color32::from_white_alpha(28));
            let first = |v: f64| (v / 16.).floor() as Coord + 1;
            for k in first(lo.0)..=(hi.0 / 16.).floor() as Coord {
                let gx = pos((k * 16) as f64, lo.1, &view, rect.min, PIXEL).x;
                clip.line_segment(
                    [Pos2::new(gx, rect.top()), Pos2::new(gx, rect.bottom())],
                    line,
                );
            }
            for k in first(lo.1)..=(hi.1 / 16.).floor() as Coord {
                let gy = pos(lo.0, (k * 16) as f64, &view, rect.min, PIXEL).y;
                clip.line_segment(
                    [Pos2::new(rect.left(), gy), Pos2::new(rect.right(), gy)],
                    line,
                );
            }
        }
        if self.map.show_claims {
            self.draw_claims_layer(&clip, &view, rect, pal);
        }
        let font = FontId::proportional(13.5);
        for wp in self.waypoints.list() {
            let is_death =
                wp.name.starts_with("死亡点") || wp.name.to_ascii_lowercase().starts_with("death");
            if (is_death && !self.map.show_deaths) || (!is_death && !self.map.show_waypoints) {
                continue;
            }
            let c = pos(
                wp.pos[0] as f64 + 0.5,
                wp.pos[2] as f64 + 0.5,
                &view,
                rect.min,
                PIXEL,
            );
            if rect.contains(c) {
                marker(&clip, c, if is_death { pal.danger } else { pal.power });
                clip.text(
                    c + egui::vec2(8., -2.),
                    Align2::LEFT_CENTER,
                    &wp.name,
                    font.clone(),
                    pal.text_primary,
                );
            }
        }
        if self.map.show_waypoints {
            if let Some(h) = self.waypoints.home {
                let c = pos(h[0] as f64 + 0.5, h[2] as f64 + 0.5, &view, rect.min, PIXEL);
                if rect.contains(c) {
                    marker(&clip, c, pal.fluid);
                    clip.text(
                        c + egui::vec2(8., -2.),
                        Align2::LEFT_CENTER,
                        tr("desk.map.home"),
                        font.clone(),
                        pal.text_primary,
                    );
                }
            }
        }
        if self.map.show_docks {
            self.draw_docks(&clip, &view, rect, info, pal);
        }
        let origin = rect.min + egui::vec2(size.0 as f32, size.1 as f32) * PIXEL / 2.;
        let shown = MapView::new(center, info.pos.y, rect, origin, PIXEL / self.map.scale);
        self.dots.draw(&clip, &shown);
        let me = pos(info.pos.x, info.pos.z, &view, rect.min, PIXEL);
        if rect.contains(me) {
            arrow(&clip, me, info.yaw, 9.);
        }

        // 顶部标题 / 坐标 / 比例尺栏。
        let top_bar = Rect::from_min_size(
            Pos2::new(rect.left(), top_y),
            egui::vec2(rect.width(), top_bar_h),
        );
        paint_hud_panel(p, top_bar, pal, pal.r1, Some(pal.accent));
        let mut header = tr_args(
            "desk.map.you",
            &[
                ("x", &format!("{:.0}", info.pos.x)),
                ("y", &format!("{:.0}", info.pos.y)),
                ("z", &format!("{:.0}", info.pos.z)),
            ],
        );
        if let Some(world) = self.hover_world(screen.width(), screen.height(), info) {
            header.push_str("  ·  ");
            header.push_str(&tr_args(
                "desk.map.pointer",
                &[
                    ("x", &format!("{:.0}", world.0)),
                    ("z", &format!("{:.0}", world.1)),
                ],
            ));
        }
        p.text(
            Pos2::new(top_bar.left() + 10.0, top_bar.center().y),
            Align2::LEFT_CENTER,
            header,
            mono_font(12.0),
            pal.text_primary,
        );
        let scale_txt = tr_args("desk.map.scale", &[("n", &self.map.scale.to_string())]);
        p.text(
            Pos2::new(top_bar.right() - 10.0, top_bar.center().y),
            Align2::RIGHT_CENTER,
            scale_txt,
            mono_font(12.0),
            pal.accent,
        );

        // 底部控制提示条。
        p.text(
            Pos2::new(screen.center().x, rect.bottom() + 9.),
            Align2::CENTER_TOP,
            tr("desk.map.controls"),
            FontId::proportional(13.0),
            pal.text_secondary,
        );
        self.draw_map_sidebar(ctx, rect, pal, info);
        self.draw_claims_drawer(ctx, rect, pal);
    }

    /// 鼠标指着的世界坐标（x, z），不在地图上时为 `None`。
    pub fn hover_world(&self, sw: f32, sh: f32, info: &HudInfo) -> Option<(f64, f64)> {
        let (mx, my) = self.map.hover?;
        let (x, y, w, h) = full_rect((sw, sh));
        if mx < x || my < y || mx >= x + w || my >= y + h {
            return None;
        }
        let center = (info.pos.x + self.map.pan.0, info.pos.z + self.map.pan.1);
        let view = Viewport::new(
            center,
            self.map.scale,
            ((w / PIXEL) as u32, (h / PIXEL) as u32),
        );
        Some(view.to_world((mx - x) / PIXEL, (my - y) / PIXEL))
    }

    /// 右键点地图：在指针处加一个路标，高度取那一列已知的地表。返回提示。
    pub fn waypoint_at_hover(&mut self, screen: (f32, f32), info: &HudInfo) -> Option<String> {
        let (wx, wz) = self.hover_world(screen.0, screen.1, info)?;
        let (x, z) = (wx.floor() as Coord, wz.floor() as Coord);
        let y = self
            .cache
            .get(x, z)
            .map_or(info.pos.y.floor() as Coord, |c| coord(c.height + 1));
        let name = (1..)
            .map(|n| format!("路标{n}"))
            .find(|n| self.waypoints.find(n).is_none())?;
        if let Err(e) = self.waypoints.add(&name, [x, y, z]) {
            return Some(e);
        }
        Some(tr_args(
            "desk.map.added",
            &[
                ("name", &name),
                ("x", &x.to_string()),
                ("y", &y.to_string()),
                ("z", &z.to_string()),
            ],
        ))
    }
}
