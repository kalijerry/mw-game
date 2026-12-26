//! 生存体征条布局计算（从 `vitals_draw.rs` 拆出，方便单元测试与复用）。

use super::vitals_icons::CELLS;
use egui::{Align2, Color32, Pos2, Rect, Stroke, StrokeKind};
use mw_play::{HungerView, VitalsView};

/// 有历练条时图标行底边到快捷栏上沿的距离。
const LIFT_WITH_XP: f32 = mw_ui::hud::XP_LIFT + 2. * mw_ui::hud::ART;
/// 无历练条时收回空槽空间，紧贴快捷栏上沿。
const LIFT_NO_XP: f32 = 3. * mw_ui::hud::ART;
/// 每颗心、每格饱腹代表的点数。
pub(super) const PER_ICON: u32 = 2;
/// 相邻图标的起点间隔，美术像素：比图标窄一格，描边叠在一起。
pub(super) const PITCH: f32 = (CELLS - 1) as f32;
/// 饱腹图标轮廓是斜的，叠着画分不清有几个，一格挨一格摆。
pub(super) const FOOD_PITCH: f32 = CELLS as f32;

pub(super) fn row_width(n: u32, art: f32, pitch: f32) -> f32 {
    if n == 0 {
        0.
    } else {
        ((n - 1) as f32 * pitch + CELLS as f32) * art
    }
}

/// 与 `mw_mod_player::xp_level` 对齐的分段递增历练等级曲线（零墙钟、确定性饱和整数运算）。
pub(crate) const fn xp_to_next_level(level: u32) -> u64 {
    let l = level as u64;
    if l <= 15 {
        2 * l + 7
    } else if l <= 30 {
        5 * l - 38
    } else {
        9u64.saturating_mul(l).saturating_sub(158)
    }
}

/// 达到指定等级所需的累计总历练点数（与 `mw_mod_player::xp_level::xp_for_level` 对齐）。
pub(crate) const fn xp_for_level(level: u32) -> u64 {
    let l = level as u128;
    let total = if l <= 16 {
        l * l + 6 * l
    } else if l <= 31 {
        let n = l - 16;
        352 + (5 * n * n + 79 * n) / 2
    } else {
        let m = l - 31;
        1507 + (9 * m * m + 233 * m) / 2
    };
    if total > u64::MAX as u128 {
        u64::MAX
    } else {
        total as u64
    }
}

/// 由累计总历练点数反查当前等级（与 `mw_mod_player::xp_level::level_from_xp` 对齐）。
pub(crate) fn level_from_xp(total_xp: u64) -> u32 {
    let (mut lo, mut hi): (u32, u32) = (0, u32::MAX);
    while lo < hi {
        let mid = lo + (hi - lo).div_ceil(2);
        if xp_for_level(mid) <= total_xp {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    lo
}

/// 计算当前等级内的历练条填充比例（`0.0..=1.0`，与 `mw_mod_player::xp_level::level_progress_ratio` 对齐）。
pub(crate) fn level_progress_ratio(total_xp: u64) -> f32 {
    let level = level_from_xp(total_xp);
    let need = if level == u32::MAX {
        return 1.0;
    } else {
        xp_to_next_level(level)
    };
    let into = total_xp.saturating_sub(xp_for_level(level)).min(need);
    if need == 0 {
        1.0
    } else {
        (into as f64 / need as f64).clamp(0.0, 1.0) as f32
    }
}

/// 计算第 `idx` 个饱腹图标对应的饱和度余量比例（`0.0..=1.0`）。
pub(super) fn saturation_fraction(saturation_milli: u32, idx: u32) -> f32 {
    let per_icon_milli = PER_ICON * 1_000;
    let rem = saturation_milli
        .saturating_sub(idx.saturating_mul(per_icon_milli))
        .min(per_icon_milli);
    rem as f32 / per_icon_milli as f32
}

/// 经验条矩形，复用 `mw_ui::hud::XP_LIFT` 与 `XP_HEIGHT` 的预留槽位。
pub(super) fn xp_bar_rect(hotbar: Rect, scale: f32) -> Rect {
    let y = hotbar.top() - mw_ui::hud::XP_LIFT * scale;
    Rect::from_min_size(
        Pos2::new(hotbar.left(), y),
        egui::vec2(hotbar.width(), mw_ui::hud::XP_HEIGHT * scale),
    )
}

/// 各条占的矩形，布局与绘制分开，方便测试。
pub(super) struct VitalsRects {
    pub xp: Option<Rect>,
    pub hearts: Rect,
    pub armor: Option<Rect>,
    pub hunger: Option<Rect>,
    pub eating: Option<Rect>,
    pub air: Option<Rect>,
}

/// 兼容默认接口：按有历练条布局（供既有布局测试调用）。
pub(super) fn vitals_rects(
    hotbar: Rect,
    scale: f32,
    art: f32,
    v: &VitalsView,
    hunger: Option<&HungerView>,
) -> VitalsRects {
    vitals_rects_for(hotbar, scale, art, v, hunger, true)
}

/// 按是否存在有效历练条计算经验/生命/护甲/饱腹/进食/氧气各行矩形。
pub(super) fn vitals_rects_for(
    hotbar: Rect,
    scale: f32,
    art: f32,
    v: &VitalsView,
    hunger: Option<&HungerView>,
    has_xp: bool,
) -> VitalsRects {
    let icon = CELLS as f32 * art;
    let xp = has_xp.then(|| xp_bar_rect(hotbar, scale));
    let lift = if has_xp { LIFT_WITH_XP } else { LIFT_NO_XP };
    let y = hotbar.top() - lift * scale - icon;
    let hearts = Rect::from_min_size(
        Pos2::new(hotbar.left(), y),
        egui::vec2(row_width(v.max_health.div_ceil(PER_ICON), art, PITCH), icon),
    );
    let armor = (v.armor > 0).then(|| {
        Rect::from_min_size(
            Pos2::new(hotbar.left(), hearts.top() - icon - art),
            egui::vec2(row_width(10, art, PITCH), icon),
        )
    });
    let right_row = |n: u32, y: f32, pitch: f32| {
        let w = row_width(n, art, pitch);
        Rect::from_min_size(Pos2::new(hotbar.right() - w, y), egui::vec2(w, icon))
    };
    let eating_active = hunger.is_some_and(|h| h.max > 0 && h.eating > 0.0);
    let hunger = hunger
        .filter(|h| h.max > 0)
        .map(|h| right_row(u32::from(h.max).div_ceil(PER_ICON), y, FOOD_PITCH));
    let eating = hunger.filter(|_| eating_active).map(|hr| {
        let bar_h = (2.5 * art).max(4.0);
        Rect::from_min_size(
            Pos2::new(hr.left(), hr.top() - bar_h - art),
            egui::vec2(hr.width(), bar_h),
        )
    });
    let air_y = if let Some(er) = eating {
        er.top() - icon - art
    } else if hunger.is_some() {
        y - icon - art
    } else {
        y
    };
    let air = (v.air_ms < v.max_air_ms).then(|| right_row(10, air_y, PITCH));
    VitalsRects {
        xp,
        hearts,
        armor,
        hunger,
        eating,
        air,
    }
}

const XP_SEGMENTS: usize = 18;

/// 绘制快捷栏上方的历练经验槽与等级数字（复用 `LIFT_WITH_XP` / `XP_LIFT` 预留位置）。
pub(super) fn draw_xp_bar(
    p: &egui::Painter,
    rect: Rect,
    ratio: Option<f32>,
    level: Option<u32>,
    pal: &super::theme_bridge::HudPalette,
    skin: Option<&mw_uipaint::GuiSkin>,
) {
    let skinned =
        skin.is_some_and(|s| s.paint_element_for_look(p, rect, "bar_xp_bg", pal.look, 2.0));
    if !skinned {
        p.rect_filled(rect, pal.r1, pal.surface_recessed);
    }
    let inner = rect.shrink(1.5);
    if let Some(f) = ratio.map(|v| v.clamp(0.0, 1.0)).filter(|&v| v > 0.0) {
        let fill_w = (inner.width() * f).floor();
        if fill_w > 0.0 {
            let fill = Rect::from_min_size(inner.min, egui::vec2(fill_w, inner.height()));
            if !skin
                .is_some_and(|s| s.paint_element_for_look(p, fill, "bar_xp_fill", pal.look, 2.0))
            {
                p.rect_filled(fill, pal.r1, pal.accent);
            }
        }
    }
    let stroke = Stroke::new(1.0_f32, pal.border_default.linear_multiply(0.6));
    for i in 1..XP_SEGMENTS {
        let x = inner.left() + (inner.width() * i as f32 / XP_SEGMENTS as f32).round();
        p.line_segment(
            [Pos2::new(x, inner.top()), Pos2::new(x, inner.bottom())],
            stroke,
        );
    }
    if !skinned {
        let border = Stroke::new(1.0_f32, pal.border_default);
        p.rect_stroke(rect, pal.r1, border, StrokeKind::Inside);
    }
    if let Some(lv) = level {
        let font = super::theme_bridge::mono_font((rect.height() * 1.1).clamp(10.0, 14.0));
        let (label, at, a) = (
            lv.to_string(),
            Pos2::new(rect.center().x, rect.top() - 1.0),
            Align2::CENTER_BOTTOM,
        );
        let g = p.layout_no_wrap(label.clone(), font.clone(), pal.text_primary);
        let badge = a.anchor_size(at, g.size()).expand2(egui::vec2(4.0, 0.5));
        p.rect_filled(badge, pal.r1, Color32::from_black_alpha(180));
        p.text(
            at + egui::vec2(1.0, 1.0),
            a,
            &label,
            font.clone(),
            Color32::from_black_alpha(220),
        );
        p.text(at, a, label, font, pal.accent);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xp_bar_sits_between_hotbar_and_vitals_when_present() {
        let hotbar = Rect::from_min_size(Pos2::new(100.0, 600.0), egui::vec2(360.0, 40.0));
        let v = VitalsView::default();
        let with_xp = vitals_rects_for(hotbar, 2.0, 4.0, &v, None, true);
        let xp = with_xp.xp.expect("有历练时应预留经验条矩形");
        assert!(xp.bottom() <= hotbar.top() && with_xp.hearts.bottom() <= xp.top());
        assert_eq!((xp.left(), xp.right()), (hotbar.left(), hotbar.right()));
        let no_xp = vitals_rects_for(hotbar, 2.0, 4.0, &v, None, false);
        assert!(no_xp.xp.is_none() && no_xp.hearts.bottom() > with_xp.hearts.bottom());
    }

    #[test]
    fn xp_curve_matches_mod_player_boundaries() {
        assert_eq!((level_from_xp(0), level_progress_ratio(0)), (0, 0.0));
        assert!((level_progress_ratio(3) - 3.0 / 7.0).abs() < 1e-6);
        assert_eq!((level_from_xp(7), level_progress_ratio(7)), (1, 0.0));
        assert_eq!((xp_for_level(16), xp_for_level(31)), (352, 1507));
        assert_eq!(
            (level_from_xp(u64::MAX), level_progress_ratio(u64::MAX)),
            (u32::MAX, 1.0)
        );
    }

    #[test]
    fn draw_xp_bar_renders_ratio_fill_and_level_number() {
        let ctx = egui::Context::default();
        let pal = super::super::theme_bridge::HudPalette::for_look(mw_ui::skin::Look::Dark);
        let rect = Rect::from_min_size(Pos2::new(100.0, 500.0), egui::vec2(200.0, 10.0));
        let out = ctx.run_ui(egui::RawInput::default(), |ui| {
            draw_xp_bar(ui.painter(), rect, Some(0.5), Some(12), &pal, None);
        });
        let filled_w = out.shapes.iter().find_map(|s| match &s.shape {
            egui::Shape::Rect(r) if r.fill == pal.accent => Some(r.rect.width()),
            _ => None,
        });
        assert_eq!(filled_w, Some((rect.shrink(1.5).width() * 0.5).floor()));
        assert!(out
            .shapes
            .iter()
            .any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.job.text == "12")));
    }

    #[test]
    fn saturation_fraction_maps_milli_points_per_drumstick() {
        assert_eq!(saturation_fraction(0, 0), 0.0);
        assert!((saturation_fraction(1_000, 0) - 0.5).abs() < 1e-6);
        assert_eq!(saturation_fraction(2_000, 0), 1.0);
        assert_eq!(saturation_fraction(2_000, 1), 0.0);
        assert!((saturation_fraction(5_000, 2) - 0.5).abs() < 1e-6);
        assert_eq!(saturation_fraction(20_000, 9), 1.0);
    }
}
