//! 纯底座 5 槽炼药台界面模型与无渲染器绘制逻辑。
//!
//! 槽位顺序：0 燃料槽（炽核粉）、1 原料槽、2..=4 三个药瓶槽。
//! 不依赖图形库、窗口或 `mw-sandbox` 规则实现，只消费 [`BrewingScreenView`] 并返回 [`BrewingSlot`]。

use crate::draw::{Align, Color, DrawList, FontStyle, Rect};
use crate::tokens::{Radius, FONT_CAPTION, FONT_H2, FONT_MICRO};

/// 炼药台 5 个交互槽位标识。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrewingSlot {
    /// 燃料槽（炽核粉）。
    Fuel,
    /// 原料槽。
    Ingredient,
    /// 药瓶槽（0..=2）。
    Bottle(usize),
}

/// 单个槽位的只读展示快照。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BrewingSlotView {
    /// 简短名称（为空表示空槽）。
    pub label: String,
    /// 堆叠数量。
    pub count: u8,
    /// 槽位指示色。
    pub tint: Option<Color>,
}

/// 炼药台窗口的纯只读快照。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BrewingScreenView {
    /// 燃料槽（炽核粉）。
    pub fuel: BrewingSlotView,
    /// 原料槽。
    pub ingredient: BrewingSlotView,
    /// 三个药瓶槽。
    pub bottles: [BrewingSlotView; 3],
    /// 已激活燃料剩余次数比例（`0.0..=1.0`）。
    pub fuel_ratio: f32,
    /// 当前酿造进度比例（`0.0..=1.0`）。
    pub progress_ratio: f32,
    /// 当前比较器信号（`0..=15`）。
    pub comparator: u8,
    /// 当前配方提示或状态文本。
    pub hint: String,
}

const SLOT_SIDE: f32 = 40.0;
const PANEL_W: f32 = 280.0;
const PANEL_H: f32 = 216.0;

/// 计算面板内的 5 个槽位矩形。
pub fn slot_rects(origin: (f32, f32)) -> [(BrewingSlot, Rect); 5] {
    let (ox, oy) = origin;
    [
        (
            BrewingSlot::Fuel,
            Rect::new(ox + 24.0, oy + 48.0, SLOT_SIDE, SLOT_SIDE),
        ),
        (
            BrewingSlot::Ingredient,
            Rect::new(ox + 120.0, oy + 44.0, SLOT_SIDE, SLOT_SIDE),
        ),
        (
            BrewingSlot::Bottle(0),
            Rect::new(ox + 64.0, oy + 124.0, SLOT_SIDE, SLOT_SIDE),
        ),
        (
            BrewingSlot::Bottle(1),
            Rect::new(ox + 120.0, oy + 136.0, SLOT_SIDE, SLOT_SIDE),
        ),
        (
            BrewingSlot::Bottle(2),
            Rect::new(ox + 176.0, oy + 124.0, SLOT_SIDE, SLOT_SIDE),
        ),
    ]
}

/// 点击坐标命中的炼药台槽位。
pub fn hit_test_slot(origin: (f32, f32), pointer: (f32, f32)) -> Option<BrewingSlot> {
    slot_rects(origin)
        .into_iter()
        .find(|(_, r)| r.contains(pointer.0, pointer.1))
        .map(|(s, _)| s)
}

/// 绘制 5 槽炼药台窗口（含燃料条、酿造进度条与比较器读数）。
pub fn draw_brewing_screen(
    out: &mut DrawList,
    origin: (f32, f32),
    view: &BrewingScreenView,
) -> Rect {
    let (ox, oy) = origin;
    let panel = Rect::new(ox, oy, PANEL_W, PANEL_H);
    let tok = out.look.tokens();
    let rad = Radius::R2.corners();
    out.fill_rounded(panel, rad, tok.surface_base);
    out.frame_rounded(panel, rad, tok.border_default, 1.0);

    out.styled_text(
        ox + 14.0,
        oy + 12.0,
        crate::i18n::tr("ui.brewing.title"),
        FONT_H2 - 2.0,
        FontStyle::Semibold,
        Some(160.0),
        tok.text_primary,
        Align::Left,
    );
    out.styled_text(
        ox + PANEL_W - 14.0,
        oy + 16.0,
        crate::i18n::tr_args(
            "ui.brewing.comparator",
            &[("level", &view.comparator.min(15).to_string())],
        ),
        FONT_MICRO,
        FontStyle::MonoNumeric,
        Some(80.0),
        tok.text_secondary,
        Align::Right,
    );

    let slots = slot_rects(origin);
    for (slot, rect) in slots {
        let data = match slot {
            BrewingSlot::Fuel => &view.fuel,
            BrewingSlot::Ingredient => &view.ingredient,
            BrewingSlot::Bottle(i) => &view.bottles[i],
        };
        let fill = data.tint.unwrap_or(tok.surface_recessed);
        out.fill_rounded(rect, Radius::R1.corners(), fill);
        out.frame_rounded(rect, Radius::R1.corners(), tok.border_default, 1.0);
        let placeholder = match slot {
            BrewingSlot::Fuel => crate::i18n::tr("ui.brewing.slot_fuel"),
            BrewingSlot::Ingredient => crate::i18n::tr("ui.brewing.slot_ingredient"),
            BrewingSlot::Bottle(_) => crate::i18n::tr("ui.brewing.slot_bottle"),
        };
        let text = if data.label.is_empty() {
            placeholder.as_str()
        } else {
            data.label.as_str()
        };
        out.styled_text(
            rect.x + rect.w * 0.5,
            rect.y + 13.0,
            text,
            FONT_MICRO,
            FontStyle::Regular,
            Some(rect.w - 4.0),
            if data.label.is_empty() {
                tok.text_secondary
            } else {
                tok.text_primary
            },
            Align::Center,
        );
        if data.count > 1 {
            out.styled_text(
                rect.right() - 3.0,
                rect.bottom() - 12.0,
                data.count.to_string(),
                FONT_MICRO,
                FontStyle::MonoNumeric,
                Some(20.0),
                tok.text_primary,
                Align::Right,
            );
        }
    }

    // 燃料条。
    let fuel_bar = Rect::new(ox + 24.0, oy + 96.0, 40.0, 6.0);
    out.fill_rounded(fuel_bar, Radius::R1.corners(), tok.surface_recessed);
    let fw = fuel_bar.w * view.fuel_ratio.clamp(0.0, 1.0);
    if fw > 0.0 {
        out.fill_rounded(
            Rect::new(fuel_bar.x, fuel_bar.y, fw, fuel_bar.h),
            Radius::R1.corners(),
            Color::rgb(0xFF9C3A),
        );
    }

    // 酿造进度条。
    let prog_bar = Rect::new(ox + 172.0, oy + 58.0, 80.0, 10.0);
    out.fill_rounded(prog_bar, Radius::R1.corners(), tok.surface_recessed);
    let pw = prog_bar.w * view.progress_ratio.clamp(0.0, 1.0);
    if pw > 0.0 {
        out.fill_rounded(
            Rect::new(prog_bar.x, prog_bar.y, pw, prog_bar.h),
            Radius::R1.corners(),
            Color::rgb(0x6CE5FF),
        );
    }
    out.styled_text(
        ox + 14.0,
        oy + PANEL_H - 26.0,
        view.hint.as_str(),
        FONT_CAPTION,
        FontStyle::Regular,
        Some(PANEL_W - 28.0),
        tok.text_secondary,
        Align::Left,
    );
    panel
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brewing_screen_hit_tests_all_five_slots_and_draws() {
        let origin = (10.0, 20.0);
        for (slot, rect) in slot_rects(origin) {
            assert_eq!(
                hit_test_slot(origin, (rect.x + 5.0, rect.y + 5.0)),
                Some(slot)
            );
        }
        assert_eq!(hit_test_slot(origin, (0.0, 0.0)), None);
        let mut dl = DrawList::default();
        let view = BrewingScreenView {
            fuel: BrewingSlotView {
                label: "fuel".into(),
                count: 3,
                tint: None,
            },
            ingredient: BrewingSlotView {
                label: "ice_ball".into(),
                count: 1,
                tint: None,
            },
            bottles: Default::default(),
            fuel_ratio: 0.75,
            progress_ratio: 0.5,
            comparator: 7,
            hint: "brewing".into(),
        };
        let panel = draw_brewing_screen(&mut dl, origin, &view);
        assert_eq!(panel.w, PANEL_W);
        assert!(!dl.cmds.is_empty());
    }
}
