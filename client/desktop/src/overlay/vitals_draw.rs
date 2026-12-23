//! 生命条、饱腹条、氧气条与熔岩热浪暗角。生命条贴快捷栏左端、饱腹条贴右端，
//! 都在快捷栏正上方；无历练进度时收回经验槽高度。死亡界面已拆至 `death_draw.rs`。

use super::theme_bridge::HudPalette;
use super::vitals_icons::{self, art_size, Fill, Tones, ARMOR, BUBBLE, CELLS, DRUMSTICK, HEART};
use super::vitals_layout::{row_width, FOOD_PITCH, PER_ICON, PITCH};
pub(super) use super::vitals_layout::{vitals_rects, vitals_rects_for};
use super::Overlay;
use egui::{Color32, Painter, Pos2, Rect, Stroke, StrokeKind};
use mw_play::{HungerView, VitalsView};

const HEART_TONES: Tones = [
    Color32::from_rgb(214, 36, 54),
    Color32::from_rgb(255, 150, 150),
    Color32::from_rgb(146, 16, 42),
];
const BURNING_TONES: Tones = [
    Color32::from_rgb(255, 140, 40),
    Color32::from_rgb(255, 224, 130),
    Color32::from_rgb(196, 80, 16),
];
const FOOD_TONES: Tones = [
    Color32::from_rgb(178, 104, 44),
    Color32::from_rgb(232, 170, 96),
    Color32::from_rgb(120, 62, 28),
];
const AIR_TONES: Tones = [
    Color32::from_rgb(104, 176, 244),
    Color32::from_rgb(232, 246, 255),
    Color32::from_rgb(52, 112, 196),
];
const ARMOR_TONES: Tones = [
    Color32::from_rgb(168, 180, 196),
    Color32::from_rgb(234, 240, 248),
    Color32::from_rgb(98, 110, 126),
];

fn fill_of(have: u32, half: Fill) -> Fill {
    match have {
        0 => Fill::Empty,
        1 => half,
        _ => Fill::Full,
    }
}

fn hearts(
    p: &Painter,
    from: Pos2,
    art: f32,
    v: &VitalsView,
    pal: &HudPalette,
    time: f64,
    reduced_motion: bool,
    hurt_flash: f32,
) {
    let tones = if v.burning {
        BURNING_TONES
    } else {
        HEART_TONES
    };
    let low_hp = v.max_health > 0 && v.health * 4 <= v.max_health;
    let pulse = if low_hp && !reduced_motion {
        ((time * 5.0).sin() * 0.5 + 0.5) as f32
    } else {
        0.0
    };
    if hurt_flash > 0.05 && !reduced_motion {
        let flash_r = Rect::from_min_size(
            from,
            egui::vec2(
                row_width(v.max_health.div_ceil(PER_ICON), art, PITCH),
                CELLS as f32 * art,
            ),
        )
        .expand(1.5);
        let a = (hurt_flash.clamp(0.0, 1.0) * 140.0).round() as u8;
        p.rect_filled(flash_r, pal.r1, Color32::from_white_alpha(a));
    }
    let dy = if low_hp && !reduced_motion && pulse > 0.72 {
        -art * 0.5
    } else {
        0.0
    };
    for i in 0..v.max_health.div_ceil(PER_ICON) {
        let at = Pos2::new(from.x + i as f32 * PITCH * art, from.y + dy);
        let have = v.health.saturating_sub(i * PER_ICON).min(PER_ICON);
        let fill = fill_of(have, Fill::Left);
        vitals_icons::draw(p, at, art, &HEART, fill, tones, pal.is_light);
    }
}

/// 计算饱腹条图标的竖直抖动偏移（像素）。
pub(super) fn shake_offset(time: f64, idx: u32, art: f32, bar: u8) -> f32 {
    let active = if bar <= 6 {
        true
    } else {
        (time.rem_euclid(3.0)) < 0.6
    };
    if !active {
        return 0.0;
    }
    let phase = (time * 18.0).floor() as u32;
    let hash = phase.wrapping_mul(31).wrapping_add(idx.wrapping_mul(17));
    match hash % 3 {
        0 => -art * 0.75,
        1 => art * 0.75,
        _ => 0.0,
    }
}

fn drumsticks(
    p: &Painter,
    right: f32,
    y: f32,
    art: f32,
    time: f64,
    h: &HungerView,
    light: bool,
    reduced_motion: bool,
) {
    for i in (0..u32::from(h.max).div_ceil(PER_ICON)).rev() {
        let dy = if h.shaking && !reduced_motion {
            shake_offset(time, i, art, h.bar)
        } else {
            0.0
        };
        let at = Pos2::new(right - (i as f32 * FOOD_PITCH + CELLS as f32) * art, y + dy);
        let have = u32::from(h.bar).saturating_sub(i * PER_ICON).min(PER_ICON);
        vitals_icons::draw(
            p,
            at,
            art,
            &DRUMSTICK,
            fill_of(have, Fill::Right),
            FOOD_TONES,
            light,
        );
    }
}

fn draw_eating_bar(p: &Painter, rect: Rect, fraction: f32, pal: &HudPalette) {
    let f = fraction.clamp(0.0, 1.0);
    p.rect_filled(rect, pal.r1, pal.surface_recessed);
    let fill = Rect::from_min_size(rect.min, egui::vec2(rect.width() * f, rect.height()));
    if fill.width() > 0.0 {
        p.rect_filled(fill, pal.r1, pal.accent);
    }
    p.rect_stroke(
        rect,
        pal.r1,
        Stroke::new(1.0_f32, pal.border_default),
        StrokeKind::Inside,
    );
}

fn bubbles(
    p: &Painter,
    right: f32,
    y: f32,
    art: f32,
    v: &VitalsView,
    light: bool,
    time: f64,
    reduced_motion: bool,
) {
    let total = 10u32;
    let per = (v.max_air_ms / total).max(1);
    let low_air = v.max_air_ms > 0 && v.air_ms * 4 <= v.max_air_ms;
    let dy = if low_air && !reduced_motion && (time * 6.0).sin() > 0.3 {
        -art * 0.5
    } else {
        0.0
    };
    for i in (0..total).rev() {
        if v.air_ms.saturating_sub(i * per) == 0 {
            continue;
        }
        let at = Pos2::new(right - (i as f32 * PITCH + CELLS as f32) * art, y + dy);
        vitals_icons::draw(p, at, art, &BUBBLE, Fill::Full, AIR_TONES, light);
    }
}

fn armor_bar(p: &Painter, from: Pos2, art: f32, v: &VitalsView, light: bool) {
    for i in 0..10u32 {
        let at = Pos2::new(from.x + i as f32 * PITCH * art, from.y);
        let have = v.armor.min(20).saturating_sub(i * PER_ICON).min(PER_ICON);
        vitals_icons::draw(
            p,
            at,
            art,
            &ARMOR,
            fill_of(have, Fill::Left),
            ARMOR_TONES,
            light,
        );
    }
}

impl Overlay {
    /// 生存模式下的生命条、饱腹条与氧气条；创造模式不画。
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_vitals(
        &self,
        p: &Painter,
        pal: &HudPalette,
        hotbar: Rect,
        scale: f32,
        v: &VitalsView,
        hunger: Option<&HungerView>,
        has_xp: bool,
        hurt_flash: f32,
        reduced_motion: bool,
    ) {
        let art = art_size(mw_ui::hud::ART * scale, p.ctx().pixels_per_point());
        let time = p.ctx().input(|i| i.time);
        let r = vitals_rects_for(hotbar, scale, art, v, hunger, has_xp);
        hearts(
            p,
            r.hearts.min,
            art,
            v,
            pal,
            time,
            reduced_motion,
            hurt_flash,
        );
        if let Some(rect) = r.armor {
            armor_bar(p, rect.min, art, v, pal.is_light);
        }
        if let (Some(h), Some(rect)) = (hunger.filter(|h| h.max > 0), r.hunger) {
            drumsticks(
                p,
                rect.right(),
                rect.top(),
                art,
                time,
                h,
                pal.is_light,
                reduced_motion,
            );
        }
        if let (Some(h), Some(rect)) = (hunger, r.eating) {
            draw_eating_bar(p, rect, h.eating, pal);
        }
        if let Some(rect) = r.air {
            bubbles(
                p,
                rect.right(),
                rect.top(),
                art,
                v,
                pal.is_light,
                time,
                reduced_motion,
            );
        }
    }
}
