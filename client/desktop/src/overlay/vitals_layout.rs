//! 生存体征条布局计算（从 `vitals_draw.rs` 拆出，方便单元测试与复用）。

use super::vitals_icons::CELLS;
use egui::{Pos2, Rect};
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

/// 各条占的矩形，布局与绘制分开，方便测试。
pub(super) struct VitalsRects {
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

/// 按是否存在有效历练条计算生命/护甲/饱腹/进食/氧气各行矩形。
pub(super) fn vitals_rects_for(
    hotbar: Rect,
    scale: f32,
    art: f32,
    v: &VitalsView,
    hunger: Option<&HungerView>,
    has_xp: bool,
) -> VitalsRects {
    let icon = CELLS as f32 * art;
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
    let hunger_rect = hunger
        .filter(|h| h.max > 0)
        .map(|h| right_row(u32::from(h.max).div_ceil(PER_ICON), y, FOOD_PITCH));
    let eating = hunger
        .filter(|h| h.max > 0 && h.eating > 0.0)
        .and(hunger_rect)
        .map(|hr| {
            let bar_h = (2.5 * art).max(4.0);
            Rect::from_min_size(
                Pos2::new(hr.left(), hr.top() - bar_h - art),
                egui::vec2(hr.width(), bar_h),
            )
        });
    let air_y = if let Some(er) = eating {
        er.top() - icon - art
    } else if hunger_rect.is_some() {
        y - icon - art
    } else {
        y
    };
    let air = (v.air_ms < v.max_air_ms).then(|| right_row(10, air_y, PITCH));
    VitalsRects {
        hearts,
        armor,
        hunger: hunger_rect,
        eating,
        air,
    }
}
