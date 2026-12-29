//! 多人同维度玩家方位指示条绘制（在 HUD 经验条上方按需显示，从 `hud.rs` 独立拆出）。
//!
//! 仅在联机、世界规则 `locatorBar` 开启、个人隐私模式关闭且存在至少一名未隐匿同维玩家时绘制；
//! 潜行、隐身、佩戴生物头颅或被服务端隐匿名单排除的玩家绝不显示。

use super::super::theme_bridge::HudPalette;
use super::super::vitals_layout::{vitals_rects_for, xp_bar_rect};
use super::super::{HudInfo, Overlay};
use egui::{Color32, Painter, Pos2, Rect, Stroke, StrokeKind};
use mw_ui::locator_bar::{project_markers, ElevArrow, LocatorMarker};

/// 方位条轨道高度（未缩放基准逻辑像素）。
const BAR_BASE_H: f32 = 7.0;
/// 方位条与下方元素（经验条或体征条）之间的最小垂直留白。
const BAR_GAP: f32 = 3.0;

/// 计算方位指示条在经验条/体征条/快捷栏上方的精确矩形，确保与快捷栏、经验条、生命/饱腹条及等级数字零重叠。
pub(super) fn locator_bar_rect(
    hotbar: Rect,
    scale: f32,
    pixels_per_point: f32,
    vitals: Option<&mw_play::VitalsView>,
    hunger: Option<&mw_play::HungerView>,
    has_xp: bool,
) -> Rect {
    let s = scale.max(0.5);
    let bar_h = (BAR_BASE_H * s.clamp(0.85, 1.5)).round();
    let mut top = hotbar.top();
    if has_xp {
        let xp = xp_bar_rect(hotbar, s);
        // 给居中的经验等级徽章留出文字高度，避免方位条压住等级数字。
        let level_badge_top = xp.top() - (xp.height() * 1.1).clamp(10.0, 14.0) - 3.0;
        top = top.min(level_badge_top);
    }
    if let Some(v) = vitals {
        let art = super::super::vitals_icons::art_size(s, pixels_per_point.max(0.5));
        let rects = vitals_rects_for(hotbar, s, art, v, hunger, has_xp);
        top = top.min(rects.hearts.top());
        if let Some(r) = rects.armor {
            top = top.min(r.top());
        }
        if let Some(r) = rects.hunger {
            top = top.min(r.top());
        }
        if let Some(r) = rects.eating {
            top = top.min(r.top());
        }
        if let Some(r) = rects.air {
            top = top.min(r.top());
        }
    }
    Rect::from_min_size(
        Pos2::new(hotbar.left(), top - bar_h - BAR_GAP * s.min(1.5)),
        egui::vec2(hotbar.width(), bar_h),
    )
}

impl Overlay {
    /// 按需在经验条上方绘制同维度玩家彩色方位点与上下高低箭头。
    pub(in super::super) fn draw_locator_bar(
        &self,
        p: &Painter,
        pal: &HudPalette,
        hotbar: Rect,
        info: &HudInfo<'_>,
    ) {
        let Some(net) = &self.net else {
            return;
        };
        if !net.locator_enabled
            || !net.show_locator_bar
            || self.privacy
            || self.window_open
            || info.vitals.is_some_and(|v| v.dead)
        {
            return;
        }
        let viewer = [info.pos.x, info.pos.y, info.pos.z];
        let markers = project_markers(viewer, info.yaw, &net.locator_samples);
        if markers.is_empty() {
            return;
        }
        let rect = locator_bar_rect(
            hotbar,
            info.gui_scale,
            p.ctx().pixels_per_point(),
            info.vitals.as_ref(),
            info.hunger.as_ref(),
            info.xp_total.is_some(),
        );
        paint_track(p, rect, pal);
        let pad_x = 6.0;
        let usable = (rect.width() - pad_x * 2.0).max(1.0);
        let center_x = rect.center().x;
        let center_y = rect.center().y;
        for marker in markers {
            let x = center_x + marker.norm_x * (usable * 0.5);
            paint_marker(p, Pos2::new(x, center_y), rect.height(), &marker, pal);
        }
    }
}

fn paint_track(p: &Painter, rect: Rect, pal: &HudPalette) {
    let radius = (rect.height() * 0.5).min(4.0);
    p.rect_filled(rect, radius, pal.surface_hud.gamma_multiply(0.85));
    p.rect_stroke(
        rect,
        radius,
        Stroke::new(1.0, pal.border_subtle),
        StrokeKind::Inside,
    );
    // 中心正前刻度线。
    let cx = rect.center().x;
    p.line_segment(
        [
            Pos2::new(cx, rect.top() + 1.5),
            Pos2::new(cx, rect.bottom() - 1.5),
        ],
        Stroke::new(1.0, pal.border_default),
    );
}

fn paint_marker(p: &Painter, pos: Pos2, track_h: f32, m: &LocatorMarker, pal: &HudPalette) {
    let alpha = if m.behind { 170 } else { 255 };
    let [r, g, b] = m.color;
    let fill = Color32::from_rgba_unmultiplied(r, g, b, alpha);
    let edge = Stroke::new(1.0, Color32::from_black_alpha(alpha.min(200)));
    let radius = ((track_h * 0.44) * m.scale).clamp(2.2, 5.2);
    p.circle_filled(pos, radius, fill);
    p.circle_stroke(pos, radius, edge);
    let arrow_h = (radius * 0.95).clamp(2.5, 4.5);
    let arrow_w = arrow_h * 0.9;
    let arrow_color = Color32::from_rgba_unmultiplied(
        pal.text_primary.r(),
        pal.text_primary.g(),
        pal.text_primary.b(),
        alpha,
    );
    match m.elev {
        ElevArrow::None => {}
        ElevArrow::Up => {
            let tip = Pos2::new(pos.x, pos.y - radius - arrow_h - 1.0);
            let pts = vec![
                tip,
                Pos2::new(pos.x - arrow_w, tip.y + arrow_h),
                Pos2::new(pos.x + arrow_w, tip.y + arrow_h),
            ];
            p.add(egui::Shape::convex_polygon(pts, arrow_color, Stroke::NONE));
        }
        ElevArrow::Down => {
            let tip = Pos2::new(pos.x, pos.y + radius + arrow_h + 1.0);
            let pts = vec![
                tip,
                Pos2::new(pos.x - arrow_w, tip.y - arrow_h),
                Pos2::new(pos.x + arrow_w, tip.y - arrow_h),
            ];
            p.add(egui::Shape::convex_polygon(pts, arrow_color, Stroke::NONE));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_ui::locator_bar::LocatorSample;

    #[test]
    fn locator_bar_clears_hotbar_xp_and_vitals_in_all_modes() {
        let hotbar = Rect::from_min_size(Pos2::new(200.0, 500.0), egui::vec2(360.0, 40.0));
        let v = mw_play::VitalsView::default();
        let creative = locator_bar_rect(hotbar, 2.0, 1.0, None, None, false);
        assert!(creative.bottom() < hotbar.top());

        let with_xp = locator_bar_rect(hotbar, 2.0, 1.0, Some(&v), None, true);
        let xp = xp_bar_rect(hotbar, 2.0);
        assert!(with_xp.bottom() < xp.top());
        let art = super::super::super::vitals_icons::art_size(2.0, 1.0);
        let vr = vitals_rects_for(hotbar, 2.0, art, &v, None, true);
        assert!(with_xp.bottom() < vr.hearts.top());
    }

    #[test]
    fn locator_bar_stays_hidden_when_empty_private_or_disabled() {
        let ctx = egui::Context::default();
        let mut o = Overlay::new(None);
        o.set_net_status(
            super::super::NetBadgeKind::Connected,
            "ok".into(),
            None,
            false,
        );
        let info = super::super::super::tests_minimap::info_at(glam::DVec3::ZERO);
        let hotbar = Rect::from_min_size(Pos2::new(200.0, 500.0), egui::vec2(360.0, 40.0));
        let pal = HudPalette::for_look(info.look);

        let count_circles = |o: &Overlay| {
            ctx.run_ui(egui::RawInput::default(), |ui| {
                o.draw_locator_bar(ui.painter(), &pal, hotbar, &info);
            })
            .shapes
            .iter()
            .filter(|s| matches!(s.shape, egui::Shape::Circle(_)))
            .count()
        };
        assert_eq!(count_circles(&o), 0);

        let net = o.net.as_mut().unwrap();
        net.locator_samples.push(LocatorSample {
            id: 2,
            pos: [0.0, 0.0, -15.0],
            crouching: false,
            concealed: false,
        });
        assert!(count_circles(&o) > 0);

        o.privacy = true;
        assert_eq!(count_circles(&o), 0);
        o.privacy = false;
        o.net.as_mut().unwrap().locator_enabled = false;
        assert_eq!(count_circles(&o), 0);
        o.net.as_mut().unwrap().locator_enabled = true;
        o.net.as_mut().unwrap().locator_samples[0].crouching = true;
        assert_eq!(count_circles(&o), 0);
    }
}
