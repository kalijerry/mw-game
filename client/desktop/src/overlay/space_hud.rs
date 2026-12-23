//! 轨道大环、熔星炉外环、太空漫步与发射场星航平视 HUD（顶部环周方位弧度尺与调度入口）。
//!
//! 仅在 `info.space_hud` 为 `Some` 时渲染；普通地表/下界严格零绘制、零 `Stage` 占位。
//! 重力/供氧微胶囊与发射场状态芯片见 `space_hud_env.rs`。

use super::space_hud_env::{draw_env_capsule, draw_launch_chip};
use super::stage::{from_layout, to_layout};
use super::theme_bridge::{mono_font, paint_hud_panel, HudPalette};
use egui::{epaint::PathShape, Align2, Painter, Pos2, Rect, Stroke};
use mw_hudlayout::{Layer, Shift, Stage};
use mw_play::{SpaceHudMode, SpaceHudView};
use std::f32::consts::TAU;

/// 绘制星航平视 HUD；`view` 为 `None` 时严格零绘制且不向 `Stage` 登记任何矩形。
pub(super) fn draw_space_hud(
    p: &Painter,
    stage: &mut Stage,
    pal: &HudPalette,
    screen: Rect,
    view: Option<&SpaceHudView>,
    phase_sec: f32,
    reduced_motion: bool,
) {
    let Some(v) = view else {
        return;
    };
    if matches!(
        v.mode,
        SpaceHudMode::OrbitalRing | SpaceHudMode::ForgeRing | SpaceHudMode::SpaceWalk
    ) {
        draw_azimuth_arc(p, stage, pal, screen, v);
        draw_env_capsule(p, stage, pal, screen, v, phase_sec, reduced_motion);
    }
    if let Some(launch) = &v.launch {
        draw_launch_chip(p, stage, pal, screen, launch);
    }
}

/// 顶部环周方位弧度尺：暖铜/晶青星轨弧线刻度 + 等宽弧度/角度读数 + 停靠点方向三角。
fn draw_azimuth_arc(
    p: &Painter,
    stage: &mut Stage,
    pal: &HudPalette,
    screen: Rect,
    v: &SpaceHudView,
) {
    let w = (screen.width() * 0.42).clamp(220.0, 360.0);
    let want = Rect::from_min_size(
        Pos2::new(screen.center().x - w * 0.5, 10.0),
        egui::vec2(w, 42.0),
    );
    let rect = from_layout(stage.place("space_azimuth", Layer::Hud, to_layout(want), Shift::Down));
    let accent = if v.mode == SpaceHudMode::OrbitalRing {
        pal.process
    } else {
        pal.accent
    };
    paint_hud_panel(p, rect, pal, pal.r2, None);

    let (left, right) = (rect.left() + 14.0, rect.right() - 14.0);
    let span = (right - left).max(40.0);
    let base_y = rect.top() + 24.0;
    let arc_y = |t: f32| {
        let u = (t - 0.5) * 2.0;
        base_y + u * u * 5.0
    };
    let pts: Vec<Pos2> = (0..=16)
        .map(|i| {
            let t = i as f32 / 16.0;
            Pos2::new(left + t * span, arc_y(t))
        })
        .collect();
    p.add(egui::Shape::line(
        pts,
        Stroke::new(1.0, accent.gamma_multiply(0.65)),
    ));

    let center_deg = v.azimuth_rad.to_degrees().rem_euclid(360.0);
    let half_fov = 60.0_f32;
    let first = ((center_deg - half_fov) / 15.0).floor() as i32;
    let last = ((center_deg + half_fov) / 15.0).ceil() as i32;
    for k in first..=last {
        let tick_deg = k as f32 * 15.0;
        let diff = tick_deg - center_deg;
        let t = 0.5 + diff / (half_fov * 2.0);
        if !(0.02..=0.98).contains(&t) {
            continue;
        }
        let (x, y, major) = (left + t * span, arc_y(t), k.rem_euclid(3) == 0);
        let tick_h = if major { 6.0 } else { 3.5 };
        p.line_segment(
            [Pos2::new(x, y - tick_h), Pos2::new(x, y)],
            Stroke::new(
                1.0,
                if major {
                    pal.text_primary
                } else {
                    pal.border_subtle
                },
            ),
        );
        if major && diff.abs() > 12.0 {
            let norm = tick_deg.rem_euclid(360.0) as i32;
            p.text(
                Pos2::new(x, y - 8.0),
                Align2::CENTER_BOTTOM,
                format!("{norm:03}°"),
                mono_font(9.5),
                pal.text_secondary,
            );
        }
    }

    for dock in &v.nearby_docks {
        let t = (0.5 + dock.rel_rad.to_degrees() / (half_fov * 2.0)).clamp(0.03, 0.97);
        let (x, y) = (left + t * span, arc_y(t) + 2.0);
        let color = if dock.powered {
            pal.logistics
        } else {
            pal.power
        };
        let tri = vec![
            Pos2::new(x, y),
            Pos2::new(x - 3.5, y + 5.5),
            Pos2::new(x + 3.5, y + 5.5),
        ];
        p.add(PathShape::convex_polygon(tri, color, Stroke::NONE));
    }

    let (cx, cy) = (rect.center().x, arc_y(0.5));
    let ptr = vec![
        Pos2::new(cx, cy - 1.0),
        Pos2::new(cx - 4.0, cy - 6.5),
        Pos2::new(cx + 4.0, cy - 6.5),
    ];
    p.add(PathShape::convex_polygon(ptr, pal.accent, Stroke::NONE));

    let rad = v.azimuth_rad.rem_euclid(TAU);
    let readout = match v.ring_u {
        Some((u, around)) => format!("{center_deg:05.1}° · {rad:.2}rad · U {u:.0}/{around:.0}"),
        None => format!("{center_deg:05.1}° · {rad:.2}rad"),
    };
    p.text(
        Pos2::new(cx, rect.top() + 3.0),
        Align2::CENTER_TOP,
        readout,
        mono_font(10.5),
        pal.text_primary,
    );
}
