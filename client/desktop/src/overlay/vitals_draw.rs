//! 生命条、饱腹条、氧气条与熔岩热浪暗角。生命条贴快捷栏左端、饱腹条贴右端，
//! 都在快捷栏正上方；无历练进度时收回经验槽高度。死亡界面已拆至 `death_draw.rs`。

use super::theme_bridge::HudPalette;
use super::vitals_icons::{self, art_size, Fill, Tones, ARMOR, BUBBLE, CELLS, DRUMSTICK, HEART};
use super::vitals_layout::{row_width, FOOD_PITCH, PER_ICON, PITCH};
pub(super) use super::vitals_layout::{vitals_rects, vitals_rects_for};
use super::Overlay;
use egui::{Color32, Painter, Pos2, Rect, Stroke, StrokeKind};
use mw_play::{HungerView, VitalsView};
use mw_uipaint::GuiSkin;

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

/// 生存体征条单帧共享样式与动画上下文。
struct VitalsStyle<'a> {
    pal: &'a HudPalette,
    skin: Option<&'a GuiSkin>,
    time: f64,
    reduced_motion: bool,
    hurt_flash: f32,
}

fn paint_vital_sprite(p: &Painter, at: Pos2, art: f32, elem: &str, st: &VitalsStyle<'_>) -> bool {
    let side = CELLS as f32 * art;
    let rect = Rect::from_min_size(at, egui::vec2(side, side));
    st.skin
        .is_some_and(|s| s.paint_element_for_look(p, rect, elem, st.pal.look, 2.0))
}

fn hearts(p: &Painter, from: Pos2, art: f32, v: &VitalsView, st: &VitalsStyle<'_>) {
    let tones = if v.burning {
        BURNING_TONES
    } else {
        HEART_TONES
    };
    let low_hp = v.max_health > 0 && v.health * 4 <= v.max_health;
    let pulse = if low_hp && !st.reduced_motion {
        ((st.time * 5.0).sin() * 0.5 + 0.5) as f32
    } else {
        0.0
    };
    if st.hurt_flash > 0.05 && !st.reduced_motion {
        let flash_r = Rect::from_min_size(
            from,
            egui::vec2(
                row_width(v.max_health.div_ceil(PER_ICON), art, PITCH),
                CELLS as f32 * art,
            ),
        )
        .expand(1.5);
        let a = (st.hurt_flash.clamp(0.0, 1.0) * 140.0).round() as u8;
        p.rect_filled(flash_r, st.pal.r1, Color32::from_white_alpha(a));
    }
    let dy = if low_hp && !st.reduced_motion && pulse > 0.72 {
        -art * 0.5
    } else {
        0.0
    };
    for i in 0..v.max_health.div_ceil(PER_ICON) {
        let at = Pos2::new(from.x + i as f32 * PITCH * art, from.y + dy);
        let have = v.health.saturating_sub(i * PER_ICON).min(PER_ICON);
        let fill = fill_of(have, Fill::Left);
        let elem = match (v.burning, fill) {
            (true, Fill::Full) => "vital_heart_burn_full",
            (true, Fill::Left | Fill::Right) => "vital_heart_burn_half",
            (false, Fill::Full) => "vital_heart_full",
            (false, Fill::Left | Fill::Right) => "vital_heart_half",
            (_, Fill::Empty) => "vital_heart_empty",
        };
        let sprite = if v.hardcore { &vitals_icons::HARDCORE_HEART } else { &HEART };
        if v.hardcore || !paint_vital_sprite(p, at, art, elem, st) {
            vitals_icons::draw(p, at, art, sprite, fill, tones, st.pal.is_light);
        }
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

const SATURATION_GOLD: Color32 = Color32::from_rgb(245, 200, 66);

fn drumsticks(p: &Painter, right: f32, y: f32, art: f32, h: &HungerView, st: &VitalsStyle<'_>) {
    let side = CELLS as f32 * art;
    let bar_h = (art * 0.75).max(1.0);
    for i in (0..u32::from(h.max).div_ceil(PER_ICON)).rev() {
        let dy = if h.shaking && !st.reduced_motion {
            shake_offset(st.time, i, art, h.bar)
        } else {
            0.0
        };
        let at = Pos2::new(right - (i as f32 * FOOD_PITCH + CELLS as f32) * art, y + dy);
        let have = u32::from(h.bar).saturating_sub(i * PER_ICON).min(PER_ICON);
        let fill = fill_of(have, Fill::Right);
        let elem = match fill {
            Fill::Full => "vital_food_full",
            Fill::Left | Fill::Right => "vital_food_half",
            Fill::Empty => "vital_food_empty",
        };
        if !paint_vital_sprite(p, at, art, elem, st) {
            vitals_icons::draw(p, at, art, &DRUMSTICK, fill, FOOD_TONES, st.pal.is_light);
        }
        let sat = super::vitals_layout::saturation_fraction(h.saturation, i);
        if sat > 0.0 {
            let icon_rect = Rect::from_min_size(at, egui::vec2(side, side));
            let gold = SATURATION_GOLD.linear_multiply(0.92);
            if sat >= 0.999 {
                let stroke = Stroke::new((art * 0.5).max(1.0), gold);
                p.rect_stroke(icon_rect.expand(0.5), 0.0, stroke, StrokeKind::Outside);
            } else {
                let w = (side * sat).max(art * 0.5).min(side);
                let rim = Rect::from_min_size(
                    Pos2::new(icon_rect.right() - w, icon_rect.bottom()),
                    egui::vec2(w, bar_h),
                );
                p.rect_filled(rim, 0.0, gold);
            }
        }
    }
}

fn draw_eating_bar(p: &Painter, rect: Rect, fraction: f32, st: &VitalsStyle<'_>) {
    let f = fraction.clamp(0.0, 1.0);
    let pal = st.pal;
    let skinned_bg = st
        .skin
        .is_some_and(|s| s.paint_element_for_look(p, rect, "bar_bg", pal.look, 2.0));
    if !skinned_bg {
        p.rect_filled(rect, pal.r1, pal.surface_recessed);
    }
    let fill = Rect::from_min_size(rect.min, egui::vec2(rect.width() * f, rect.height()));
    if fill.width() > 0.0
        && !st
            .skin
            .is_some_and(|s| s.paint_element_for_look(p, fill, "bar_energy", pal.look, 2.0))
    {
        p.rect_filled(fill, pal.r1, pal.accent);
    }
    if !skinned_bg {
        p.rect_stroke(
            rect,
            pal.r1,
            Stroke::new(1.0_f32, pal.border_default),
            StrokeKind::Inside,
        );
    }
}

fn bubbles(p: &Painter, right: f32, y: f32, art: f32, v: &VitalsView, st: &VitalsStyle<'_>) {
    let total = 10u32;
    let per = (v.max_air_ms / total).max(1);
    let low_air = v.max_air_ms > 0 && v.air_ms * 4 <= v.max_air_ms;
    let dy = if low_air && !st.reduced_motion && (st.time * 6.0).sin() > 0.3 {
        -art * 0.5
    } else {
        0.0
    };
    for i in (0..total).rev() {
        let rem = v.air_ms.saturating_sub(i * per);
        if rem == 0 {
            continue;
        }
        let at = Pos2::new(right - (i as f32 * PITCH + CELLS as f32) * art, y + dy);
        let elem = if rem * 2 <= per {
            "vital_air_pop"
        } else {
            "vital_air_full"
        };
        if !paint_vital_sprite(p, at, art, elem, st) {
            vitals_icons::draw(p, at, art, &BUBBLE, Fill::Full, AIR_TONES, st.pal.is_light);
        }
    }
}

fn armor_bar(p: &Painter, from: Pos2, art: f32, v: &VitalsView, st: &VitalsStyle<'_>) {
    for i in 0..10u32 {
        let at = Pos2::new(from.x + i as f32 * PITCH * art, from.y);
        let have = v.armor.min(20).saturating_sub(i * PER_ICON).min(PER_ICON);
        let fill = fill_of(have, Fill::Left);
        let elem = match fill {
            Fill::Full => "vital_armor_full",
            Fill::Left | Fill::Right => "vital_armor_half",
            Fill::Empty => "vital_armor_empty",
        };
        if !paint_vital_sprite(p, at, art, elem, st) {
            vitals_icons::draw(p, at, art, &ARMOR, fill, ARMOR_TONES, st.pal.is_light);
        }
    }
}

impl Overlay {
    /// 生存模式下的生命条、饱腹条与氧气条；创造模式不画。
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_vitals(
        &self,
        p: &Painter,
        pal: &HudPalette,
        skin: Option<&GuiSkin>,
        hotbar: Rect,
        scale: f32,
        v: &VitalsView,
        hunger: Option<&HungerView>,
        xp_ratio: Option<f32>,
        xp_level: u32,
        hurt_flash: f32,
        reduced_motion: bool,
    ) {
        if pal.look == mw_ui::skin::Look::Glass {
            super::vitals_glass::draw(
                p,
                pal,
                hotbar,
                scale,
                v,
                hunger,
                xp_ratio,
                xp_level,
                hurt_flash,
                reduced_motion,
            );
            return;
        }
        let art = art_size(mw_ui::hud::ART * scale, p.ctx().pixels_per_point());
        let st = VitalsStyle {
            pal,
            skin,
            time: p.ctx().input(|i| i.time),
            reduced_motion,
            hurt_flash,
        };
        let r = vitals_rects_for(hotbar, scale, art, v, hunger, xp_ratio.is_some());
        if let Some(rect) = r.xp {
            let lv = xp_ratio.map(|_| xp_level);
            super::vitals_layout::draw_xp_bar(p, rect, xp_ratio, lv, pal, skin);
        }
        hearts(p, r.hearts.min, art, v, &st);
        if let Some(rect) = r.armor {
            armor_bar(p, rect.min, art, v, &st);
        }
        if let (Some(h), Some(rect)) = (hunger.filter(|h| h.max > 0), r.hunger) {
            drumsticks(p, rect.right(), rect.top(), art, h, &st);
        }
        if let (Some(h), Some(rect)) = (hunger, r.eating) {
            draw_eating_bar(p, rect, h.eating, &st);
        }
        if let Some(rect) = r.air {
            bubbles(p, rect.right(), rect.top(), art, v, &st);
        }
    }
}
