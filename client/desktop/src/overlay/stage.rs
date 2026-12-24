//! 平视显示的层叠与避让：把 `mw-hudlayout` 接到 egui 的矩形和文字上。
//!
//! 固定位置的元素（快捷栏、生命条）先登记，状态行和提示后请求位置，
//! 这样窗口再窄、元素再多，文字也不会被快捷栏盖住。

use super::hud::HudInfo;
use super::vitals_draw::vitals_rects;
use egui::{Align2, Color32, FontId, Painter, Pos2, Rect};
use mw_hudlayout::{Layer, Rect as LRect, Shift, Stage};

pub(super) fn to_layout(r: Rect) -> LRect {
    LRect::new(r.min.x, r.min.y, r.width(), r.height())
}

pub(super) fn from_layout(r: LRect) -> Rect {
    Rect::from_min_size(Pos2::new(r.x, r.y), egui::vec2(r.w, r.h))
}

/// 准星在屏幕中心的预留半宽（像素）。实际准星 ±8，额外留出间距避免贴边。
pub(super) const CROSSHAIR_HALF: f32 = 16.;

/// 准星中心占位矩形（世界层，供信息层与提示层避让）。
pub(super) fn crosshair_rect(screen: Rect) -> Rect {
    Rect::from_center_size(
        screen.center(),
        egui::vec2(CROSSHAIR_HALF * 2., CROSSHAIR_HALF * 2.),
    )
}

/// 本帧已经占住位置的常驻元素：准星、快捷栏，以及生存模式的各条。
pub(super) fn hud_stage(screen: Rect, hotbar: Rect, info: &HudInfo) -> Stage {
    let mut stage = Stage::new(to_layout(screen), 4.);
    stage.reserve("crosshair", Layer::World, to_layout(crosshair_rect(screen)));
    stage.reserve("hotbar", Layer::Hud, to_layout(hotbar));
    if let Some(v) = info.vitals.as_ref().filter(|v| !v.dead) {
        let scale = info.gui_scale.max(0.5);
        // 按名义尺寸预留：实际图标对齐到整像素后只会更小。
        let art = mw_ui::hud::ART * scale;
        let r = vitals_rects(hotbar, scale, art, v, info.hunger.as_ref());
        stage.reserve("hearts", Layer::Hud, to_layout(r.hearts));
        for (id, rect) in [("armor", r.armor), ("hunger", r.hunger), ("air", r.air)] {
            if let Some(rect) = rect {
                stage.reserve(id, Layer::Hud, to_layout(rect));
            }
        }
    }
    stage
}

/// 若当前存在准星信息卡，将其逻辑矩形登记进 `Stage`（顶部居中通道）。
pub(super) fn reserve_look_card(stage: &mut Stage, rect: Option<Rect>) {
    if let Some(r) = rect.filter(|r| r.width() > 0.0 && r.height() > 0.0) {
        stage.reserve("look_card", Layer::Hud, to_layout(r));
    }
}

/// 若当前可见触屏按钮，将其外包边界矩形逐一登记进 `Stage`（防止 HUD 文字压住触屏热区）。
pub(super) fn reserve_touch(stage: &mut Stage, rects: &[Rect]) {
    const NAMES: [&str; 16] = [
        "touch_0", "touch_1", "touch_2", "touch_3", "touch_4", "touch_5", "touch_6", "touch_7",
        "touch_8", "touch_9", "touch_10", "touch_11", "touch_12", "touch_13", "touch_14",
        "touch_15",
    ];
    for (r, id) in rects.iter().zip(NAMES) {
        if r.width() > 0.0 && r.height() > 0.0 {
            stage.reserve(id, Layer::Hud, to_layout(*r));
        }
    }
}

/// 给一块文字找不被快捷栏和各条盖住的位置，往上挪。
pub(super) fn place_up(stage: &mut Stage, id: &'static str, layer: Layer, want: Rect) -> Rect {
    from_layout(stage.place(id, layer, to_layout(want), Shift::Up))
}

/// 量出文字（含底板）的大小，请求一个不被快捷栏等盖住的位置，往上挪。返回新的锚点位置。
#[allow(clippy::too_many_arguments)]
pub(super) fn placed(
    p: &Painter,
    stage: &mut Stage,
    id: &'static str,
    layer: Layer,
    at: Pos2,
    anchor: Align2,
    text: &str,
    size: f32,
) -> (Pos2, Align2) {
    placed_dir(p, stage, (id, layer, Shift::Up), (at, anchor), text, size)
}

/// 同 [`placed`]，可指定往哪边挪。`who` 是（登记名、层级、避让方向）。
pub(super) fn placed_dir(
    p: &Painter,
    stage: &mut Stage,
    who: (&'static str, Layer, Shift),
    place: (Pos2, Align2),
    text: &str,
    size: f32,
) -> (Pos2, Align2) {
    let (id, layer, dir) = who;
    let size = p
        .layout_no_wrap(text.to_string(), FontId::proportional(size), Color32::WHITE)
        .size();
    let want = place
        .1
        .anchor_size(place.0, size)
        .expand2(super::goal::LABEL_PAD);
    let r =
        from_layout(stage.place(id, layer, to_layout(want), dir)).shrink2(super::goal::LABEL_PAD);
    (r.min, Align2::LEFT_TOP)
}

#[cfg(test)]
mod tests;
