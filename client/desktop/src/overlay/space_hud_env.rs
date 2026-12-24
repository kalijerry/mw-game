//! 星航平视 HUD 的重力/供氧微胶囊与发射场状态芯片（从 `space_hud.rs` 拆出）。

use super::stage::{from_layout, to_layout};
use super::theme_bridge::{mono_font, paint_hud_panel, semibold_font, HudPalette};
use egui::{Align2, Color32, Painter, Pos2, Rect, Stroke};
use mw_hudlayout::{Layer, Shift, Stage};
use mw_play::{LaunchHudChip, SpaceHudMode, SpaceHudView};
use mw_ui::i18n::{tr, tr_args};
use std::f32::consts::TAU;

/// 太空服低氧告警阈值（低于 25% 切 `func.danger`）。
const LOW_OXYGEN_THRESHOLD: f32 = 0.25;

/// 重力倍率、磁力靴与太空服供氧/舱压微胶囊。
pub(super) fn draw_env_capsule(
    p: &Painter,
    stage: &mut Stage,
    pal: &HudPalette,
    screen: Rect,
    v: &SpaceHudView,
    phase_sec: f32,
    reduced_motion: bool,
) {
    let w = 224.0_f32.min((screen.width() - 24.0).max(168.0));
    let h = if v.vacuum { 44.0 } else { 26.0 };
    let want = Rect::from_min_size(
        Pos2::new(screen.center().x - w * 0.5, 58.0),
        egui::vec2(w, h),
    );
    let rect = from_layout(stage.place("space_env", Layer::Info, to_layout(want), Shift::Down));
    let low_o2 = v.vacuum && v.oxygen_ratio < LOW_OXYGEN_THRESHOLD;
    let pulse = if low_o2 && !reduced_motion {
        0.55 + 0.45 * (phase_sec * TAU / 1.2).sin().abs()
    } else {
        1.0
    };
    let bar_color = if low_o2 {
        pal.danger.gamma_multiply(pulse)
    } else if v.zero_g {
        pal.process
    } else {
        pal.accent
    };
    paint_hud_panel(p, rect, pal, pal.r2, Some(bar_color));

    let grav_text = if v.zero_g {
        tr("desk.space.zero_g")
    } else {
        tr_args(
            "desk.space.gravity",
            &[("g", &format!("{:.2}", v.gravity_g))],
        )
    };
    p.text(
        Pos2::new(rect.left() + 10.0, rect.top() + 13.0),
        Align2::LEFT_CENTER,
        grav_text,
        mono_font(11.5),
        if v.zero_g {
            pal.process
        } else {
            pal.text_primary
        },
    );
    let mode_tag = if v.mag_boots {
        tr("desk.space.mag_boots")
    } else {
        tr(match v.mode {
            SpaceHudMode::OrbitalRing => "desk.space.mode_ring",
            SpaceHudMode::ForgeRing => "desk.space.mode_forge",
            SpaceHudMode::SpaceWalk => "desk.space.mode_walk",
            SpaceHudMode::LaunchSite => "desk.space.mode_launch",
        })
    };
    p.text(
        Pos2::new(rect.right() - 8.0, rect.top() + 13.0),
        Align2::RIGHT_CENTER,
        mode_tag,
        semibold_font(p.ctx(), 10.5),
        if v.mag_boots {
            pal.accent
        } else {
            pal.text_secondary
        },
    );
    if !v.vacuum {
        return;
    }
    let bar = Rect::from_min_size(
        Pos2::new(rect.left() + 10.0, rect.top() + 26.0),
        egui::vec2((rect.width() - 94.0).max(40.0), 8.0),
    );
    p.rect_filled(bar, pal.r1, pal.surface_recessed);
    let fw = bar.width() * v.oxygen_ratio.clamp(0.0, 1.0);
    if fw > 0.5 {
        let fill = if low_o2 {
            pal.danger.gamma_multiply(pulse)
        } else {
            pal.fluid
        };
        p.rect_filled(
            Rect::from_min_size(bar.min, egui::vec2(fw, bar.height())),
            pal.r1,
            fill,
        );
    }
    p.rect_stroke(
        bar,
        pal.r1,
        Stroke::new(
            1.0,
            if low_o2 {
                pal.danger
            } else {
                pal.border_subtle
            },
        ),
        egui::StrokeKind::Inside,
    );
    let o2_pct = (v.oxygen_ratio * 100.0).round() as i32;
    p.text(
        Pos2::new(rect.right() - 8.0, bar.center().y),
        Align2::RIGHT_CENTER,
        format!("O2 {o2_pct:3}% {:.0}kPa", v.pressure_kpa),
        mono_font(10.0),
        if low_o2 {
            pal.danger
        } else {
            pal.text_secondary
        },
    );
}

/// 发射场与轨道载荷状态芯片：倒计时、燃料加注进度与目标轨道停靠点摘要。
pub(super) fn draw_launch_chip(
    p: &Painter,
    stage: &mut Stage,
    pal: &HudPalette,
    screen: Rect,
    launch: &LaunchHudChip,
) {
    let w = 224.0_f32.min((screen.width() - 24.0).max(168.0));
    let want = Rect::from_min_size(
        Pos2::new(screen.center().x - w * 0.5, 108.0),
        egui::vec2(w, 44.0),
    );
    let rect = from_layout(stage.place("space_launch", Layer::Info, to_layout(want), Shift::Down));
    let accent = if launch.held { pal.power } else { pal.process };
    paint_hud_panel(p, rect, pal, pal.r2, Some(accent));
    let right_txt = match launch.countdown_sec {
        Some(sec) => format!("T-{:02}:{:02}", (sec as u32) / 60, (sec as u32) % 60),
        None => format!("{:.0}%", launch.fuel_ratio * 100.0),
    };
    p.text(
        Pos2::new(rect.left() + 10.0, rect.top() + 12.0),
        Align2::LEFT_CENTER,
        tr(launch.phase_key),
        semibold_font(p.ctx(), 11.5),
        pal.text_primary,
    );
    p.text(
        Pos2::new(rect.right() - 8.0, rect.top() + 12.0),
        Align2::RIGHT_CENTER,
        right_txt,
        mono_font(11.5),
        accent,
    );
    let bar = Rect::from_min_size(
        Pos2::new(rect.left() + 10.0, rect.top() + 26.0),
        egui::vec2((rect.width() - 104.0).max(40.0), 7.0),
    );
    p.rect_filled(bar, pal.r1, pal.surface_recessed);
    let fw = bar.width() * launch.fuel_ratio.clamp(0.0, 1.0);
    if fw > 0.5 {
        p.rect_filled(
            Rect::from_min_size(bar.min, egui::vec2(fw, bar.height())),
            pal.r1,
            if launch.held {
                pal.power
            } else {
                pal.logistics
            },
        );
    }
    let dock_label = launch
        .target_dock_key
        .map(tr)
        .unwrap_or_else(|| tr("desk.space.orbit_target"));
    let col = Color32::from_rgba_unmultiplied(
        pal.text_secondary.r(),
        pal.text_secondary.g(),
        pal.text_secondary.b(),
        235,
    );
    p.text(
        Pos2::new(rect.right() - 8.0, bar.center().y),
        Align2::RIGHT_CENTER,
        dock_label,
        mono_font(10.0),
        col,
    );
}
