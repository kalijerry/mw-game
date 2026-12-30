//! 「玻璃」外观的生存体征：图标、圆角条加数值，占位沿用 [`super::vitals_layout`]。
//!
//! 生命条掉血后留一段白色残影，再缩回到当前值；减弱动态效果时直接到位。

use super::theme_bridge::{mono_font, HudPalette};
use super::vitals_icons::{self, art_size, Fill, Sprite, Tones};
use super::vitals_layout::vitals_rects_for;
use egui::{Align2, Color32, Id, Painter, Pos2, Rect, Vec2};
use mw_play::{HungerView, VitalsView};

/// 残影每秒缩回的比例。
const TRAIL_PER_SEC: f32 = 0.7;
const TEXT: f32 = 11.0;

/// 一条体征要画的内容。
struct Bar<'a> {
    icon: &'a Sprite,
    tones: Tones,
    color: Color32,
    now: u32,
    max: u32,
    /// 残影到的比例，不小于当前值。
    trail: f32,
}

fn ratio(now: u32, max: u32) -> f32 {
    if max == 0 {
        0.0
    } else {
        (now as f32 / max as f32).clamp(0.0, 1.0)
    }
}

/// 下一帧的残影位置：回血立即跟上，掉血慢慢缩回。
fn next_trail(last: f32, now: f32, dt: f32, reduced_motion: bool) -> f32 {
    if reduced_motion || last <= now {
        now
    } else {
        (last - TRAIL_PER_SEC * dt).max(now)
    }
}

fn paint_bar(p: &Painter, row: Rect, scale: f32, bar: &Bar<'_>, pal: &HudPalette) {
    let art = art_size(scale * mw_ui::hud::ART, p.ctx().pixels_per_point());
    let icon = vitals_icons::CELLS as f32 * art;
    let at = Pos2::new(row.left(), row.center().y - icon * 0.5);
    vitals_icons::draw(p, at, art, bar.icon, Fill::Full, bar.tones, false);

    let font = mono_font(TEXT * scale);
    let label = format!("{}/{}", bar.now, bar.max);
    let label_w = 40.0 * scale;
    let h = 8.0 * scale;
    let left = row.left() + icon + 5.0 * scale;
    let right = (row.right() - label_w).max(left);
    let track = Rect::from_min_max(
        Pos2::new(left, row.center().y - h * 0.5),
        Pos2::new(right, row.center().y + h * 0.5),
    );
    p.rect_filled(track.expand(1.0), h, pal.surface_hud);
    let part = |f: f32| {
        // 有值时至少画成一个圆点，不缩成看不见的细线。
        let w = (track.width() * f).max(if f > 0.0 { h } else { 0.0 });
        Rect::from_min_size(track.min, Vec2::new(w.min(track.width()), h))
    };
    let f = ratio(bar.now, bar.max);
    if bar.trail > f {
        p.rect_filled(part(bar.trail), h, Color32::from_white_alpha(190));
    }
    if f > 0.0 {
        let fill = part(f);
        p.rect_filled(fill, h, bar.color);
        let shine = Rect::from_min_size(
            fill.min + Vec2::new(h * 0.5, scale),
            Vec2::new((fill.width() - h).max(0.0), 1.5 * scale),
        );
        p.rect_filled(shine, scale, Color32::from_white_alpha(90));
    }
    let text_at = Pos2::new(track.right() + 6.0 * scale, row.center().y);
    let shade = Color32::from_black_alpha(190);
    p.text(
        text_at + Vec2::splat(1.0),
        Align2::LEFT_CENTER,
        &label,
        font.clone(),
        shade,
    );
    p.text(text_at, Align2::LEFT_CENTER, &label, font, pal.text_primary);
}

fn tones(main: Color32) -> Tones {
    let mix = |to: u8, by: f32| {
        let f = |v: u8| (f32::from(v) + (f32::from(to) - f32::from(v)) * by) as u8;
        Color32::from_rgb(f(main.r()), f(main.g()), f(main.b()))
    };
    [main, mix(255, 0.45), mix(0, 0.3)]
}

/// 生命残影存在 `egui` 的临时数据里，换世界或重生后随当前值跟上。
fn health_trail(p: &Painter, now: f32, reduced_motion: bool) -> f32 {
    let id = Id::new("mw-glass-health-trail");
    let dt = p.ctx().input(|i| i.stable_dt).min(0.1);
    p.ctx().data_mut(|d| {
        let last = d.get_temp::<f32>(id).unwrap_or(now);
        let next = next_trail(last, now, dt, reduced_motion);
        d.insert_temp(id, next);
        next
    })
}

/// 计算玻璃外观生命条受击脉冲叠加的透明度（0..=140）。
pub(super) fn hurt_pulse_alpha(hurt_flash: f32, reduced_motion: bool) -> u8 {
    if reduced_motion || hurt_flash <= 0.05 {
        return 0;
    }
    (hurt_flash.clamp(0.0, 1.0) * 140.0).round() as u8
}

/// 计算饱和度余量相对饱腹上限的比例（`0.0..=1.0`）。
pub(super) fn saturation_ratio(saturation_milli: u32, max_food: u8) -> f32 {
    ratio(saturation_milli, u32::from(max_food).saturating_mul(1_000))
}

/// 画生命、护甲、饱腹、进食、氧气和经验槽。
#[allow(clippy::too_many_arguments)]
pub(super) fn draw(
    p: &Painter,
    pal: &HudPalette,
    hotbar: Rect,
    scale: f32,
    v: &VitalsView,
    hunger: Option<&HungerView>,
    xp_ratio: Option<f32>,
    xp_level: u32,
    hurt_flash: f32,
    reduced_motion: bool,
) {
    let art = art_size(mw_ui::hud::ART * scale, p.ctx().pixels_per_point());
    let rects = vitals_rects_for(hotbar, scale, art, v, hunger, xp_ratio.is_some());
    if let Some(r) = rects.xp {
        let lv = xp_ratio.map(|_| xp_level);
        super::vitals_layout::draw_xp_bar(p, r, xp_ratio, lv, pal, None);
    }
    let half = hotbar.width() * 0.5 - 8.0 * scale;
    let left = |r: Rect| Rect::from_min_size(r.min, Vec2::new(half, r.height()));
    let right = |r: Rect| {
        let min = Pos2::new(hotbar.right() - half, r.top());
        Rect::from_min_size(min, Vec2::new(half, r.height()))
    };
    let health_row = left(rects.hearts);
    let hurt_alpha = hurt_pulse_alpha(hurt_flash, reduced_motion);
    if hurt_alpha > 0 {
        p.rect_filled(
            health_row.expand(1.5),
            pal.r1,
            Color32::from_white_alpha(hurt_alpha),
        );
    }
    let health = ratio(v.health, v.max_health);
    let color = if v.burning {
        Color32::from_rgb(0xfb, 0x92, 0x3c)
    } else {
        pal.danger
    };
    let bar = Bar {
        icon: if v.hardcore {
            &vitals_icons::HARDCORE_HEART
        } else {
            &vitals_icons::HEART
        },
        tones: tones(color),
        color,
        now: v.health,
        max: v.max_health,
        trail: health_trail(p, health, reduced_motion),
    };
    paint_bar(p, health_row, scale, &bar, pal);
    let plain = |icon, color, now, max| Bar {
        icon,
        tones: tones(color),
        color,
        now,
        max,
        trail: 0.0,
    };
    if let Some(r) = rects.armor {
        let steel = Color32::from_rgb(0xb4, 0xc0, 0xcf);
        let bar = plain(&vitals_icons::ARMOR, steel, v.armor.min(20), 20);
        paint_bar(p, left(r), scale, &bar, pal);
    }
    if let (Some(h), Some(r)) = (hunger, rects.hunger) {
        let (now, max) = (u32::from(h.bar), u32::from(h.max));
        let row = right(r);
        let bar = plain(&vitals_icons::DRUMSTICK, pal.power, now, max);
        paint_bar(p, row, scale, &bar, pal);
        let sat = saturation_ratio(h.saturation, h.max);
        if sat > 0.0 {
            let icon = vitals_icons::CELLS as f32 * art;
            let track_l = row.left() + icon + 5.0 * scale;
            let track_r = (row.right() - 40.0 * scale).max(track_l);
            let trim_w = (track_r - track_l) * sat;
            let trim_y = row.center().y + 4.0 * scale + 1.0;
            let trim =
                Rect::from_min_size(Pos2::new(track_l, trim_y), Vec2::new(trim_w, 1.5 * scale));
            p.rect_filled(trim, scale, Color32::from_rgb(245, 200, 66));
        }
    }
    if let (Some(h), Some(r)) = (hunger, rects.eating) {
        let row = right(r);
        p.rect_filled(row, row.height(), pal.surface_hud);
        let w = row.width() * h.eating.clamp(0.0, 1.0);
        let done = Rect::from_min_size(row.min, Vec2::new(w, row.height()));
        p.rect_filled(done, row.height(), pal.accent);
    }
    if let Some(r) = rects.air {
        // 氧气按十分之一显示，读数不逐毫秒跳。
        let now = (ratio(v.air_ms, v.max_air_ms) * 10.0).ceil() as u32;
        let bar = plain(&vitals_icons::BUBBLE, pal.fluid, now, 10);
        paint_bar(p, right(r), scale, &bar, pal);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trail_shrinks_after_damage_and_follows_healing() {
        let t = next_trail(1.0, 0.5, 0.1, false);
        assert!(t < 1.0 && t > 0.5);
        assert_eq!(next_trail(0.52, 0.5, 0.1, false), 0.5);
        assert_eq!(next_trail(0.3, 0.8, 0.1, false), 0.8);
        assert_eq!(next_trail(1.0, 0.5, 0.1, true), 0.5);
    }

    #[test]
    fn ratio_handles_empty_and_overfull() {
        assert_eq!(ratio(3, 0), 0.0);
        assert_eq!(ratio(30, 20), 1.0);
    }

    #[test]
    fn hurt_pulse_respects_threshold_clamping_and_reduced_motion() {
        assert_eq!(hurt_pulse_alpha(0.05, false), 0);
        assert_eq!(hurt_pulse_alpha(0.5, false), 70);
        assert_eq!(hurt_pulse_alpha(1.5, false), 140);
        assert_eq!(hurt_pulse_alpha(0.9, true), 0);
    }

    #[test]
    fn saturation_ratio_clamps_to_max_food_milli() {
        assert_eq!(saturation_ratio(0, 20), 0.0);
        assert!((saturation_ratio(5_000, 20) - 0.25).abs() < 1e-6);
        assert_eq!(saturation_ratio(25_000, 20), 1.0);
        assert_eq!(saturation_ratio(1_000, 0), 0.0);
    }
}
