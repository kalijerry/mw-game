//! 全屏地图：统一主题顶栏（坐标/比例尺）、可折叠右侧图例与路标工具条、指针换算。右键菜单在 `map_menu`。

use super::hud::HudInfo;
use super::map_draw::{arrow, full_rect, pos, upload, PIXEL};
use super::map_view::MapView;
use super::theme_bridge::{mono_font, paint_hud_panel, HudPalette};
use super::Overlay;
use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Stroke, StrokeKind};
use mw_map::{render, Viewport};
use mw_ui::i18n::{tr, tr_args};
use mw_world::Coord;

impl Overlay {
    /// 地图对准告警设备。允许路标时，在这次会话的地图上短暂标出该格。
    pub(crate) fn locate_bottleneck(&mut self, player: (f64, f64), at: [Coord; 3]) {
        self.map.open = true;
        self.map
            .focus_world(player, (at[0] as f64 + 0.5, at[2] as f64 + 0.5));
        self.map.bottleneck_pin = (!self.limits.no_waypoints).then_some((at, self.now + 120.0));
    }

    pub(super) fn bottleneck_pin(&self) -> Option<([Coord; 3], f64)> {
        self.map
            .bottleneck_pin
            .filter(|_| !self.limits.no_waypoints && self.map.show_waypoints)
    }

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
        self.draw_full_waypoints(&clip, &view, rect, (info.pos.x, info.pos.z), pal);
        if let Some(([x, _, z], _)) = self.bottleneck_pin() {
            let pin = pos(x as f64 + 0.5, z as f64 + 0.5, &view, rect.min, PIXEL);
            if rect.contains(pin) {
                super::map_draw::marker(&clip, pin, pal.danger);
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
        let pointer = self.hover_world(screen.width(), screen.height(), info);
        let header = coordinates(self.privacy, info.pos, pointer);
        p.text(
            Pos2::new(top_bar.left() + 10.0, top_bar.center().y),
            Align2::LEFT_CENTER,
            header,
            mono_font(12.0),
            pal.text_primary,
        );
        let scale_txt = tr_args("desk.map.scale", &[("n", &self.map.scale.to_string())]);
        let scale_g = p.layout_no_wrap(scale_txt, mono_font(12.0), pal.accent);
        let scale_w = scale_g.size().x;
        p.galley(
            Pos2::new(
                top_bar.right() - 10.0 - scale_w,
                top_bar.center().y - scale_g.size().y * 0.5,
            ),
            scale_g,
            pal.accent,
        );
        self.draw_map_privacy_button(ctx, p, top_bar, pal, scale_w);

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
        self.draw_map_menu(ctx, rect, pal, info);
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
}

/// 与小地图和右键菜单一样显示所在格，负坐标也向下取整。
fn coordinates(hidden: bool, pos: glam::DVec3, pointer: Option<(f64, f64)>) -> String {
    let axis = |v: f64| mw_ui::privacy::mask_axis(hidden, v.floor() as Coord);
    let mut header = tr_args(
        "desk.map.you",
        &[
            ("x", &axis(pos.x)),
            ("y", &axis(pos.y)),
            ("z", &axis(pos.z)),
        ],
    );
    if let Some((x, z)) = pointer {
        header.push_str("  ·  ");
        header.push_str(&tr_args(
            "desk.map.pointer",
            &[("x", &axis(x)), ("z", &axis(z))],
        ));
    }
    header
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::DVec3;

    #[test]
    fn player_and_pointer_show_the_containing_cell() {
        let pos = DVec3::new(12.75, 70.9, -34.25);
        let player = tr_args("desk.map.you", &[("x", "12"), ("y", "70"), ("z", "-35")]);
        assert_eq!(coordinates(false, pos, None), player);
        for (at, x, z) in [
            ((-0.01, 0.99), "-1", "0"),
            ((-2., 3.), "-2", "3"),
            (
                (4_294_967_296.75, -4_294_967_296.25),
                "4294967296",
                "-4294967297",
            ),
        ] {
            let pointer = tr_args("desk.map.pointer", &[("x", x), ("z", z)]);
            assert_eq!(
                coordinates(false, pos, Some(at)),
                format!("{player}  ·  {pointer}")
            );
        }
    }

    #[test]
    fn privacy_masks_both_positions() {
        let header = coordinates(true, DVec3::new(-8.1, 64., 7.9), Some((-3.1, 15.)));
        assert_eq!(header.matches(mw_ui::privacy::HIDDEN_COORDS).count(), 5);
        assert!(!header.contains(|c: char| c.is_ascii_digit()));
    }
}
