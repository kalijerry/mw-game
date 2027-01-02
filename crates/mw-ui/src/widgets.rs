//! 通用小部件的绘制：格子、按钮、量表、悬停提示。

pub mod button;
pub mod controls;
pub mod fluid_bar;
pub mod gauge;
pub mod item_picker;
pub mod keycap;
pub mod modal;
pub mod scroll;
pub mod segmented;
pub mod toast;
pub mod toggle;

pub use button::{
    button, button_activate, button_hit_rect, button_state, draw_button, ButtonOptions,
    ButtonState, ButtonVariant,
};
pub use controls::{
    search_field, slider, slider_tick_sound, slider_with_ticks, tab, tab_sound, tab_styled,
    text_field, TabLayout,
};
pub use fluid_bar::{draw_fluid_bar, format_fluid_label, FluidBarOrientation, FluidBarSpec};
pub use gauge::{
    draw_arc_gauge, draw_flow_bar, draw_sparkline, ArcGaugeSpec, ArcThreshold, FlowState,
    SparkSeries,
};
pub use item_picker::{draw_item_picker, fuzzy_match, ItemPickerState, PickerItem};
pub use keycap::{
    draw_input_prompt, draw_keycap, draw_pad_badge, key_short_label, pad_short_label,
};
pub use modal::{
    draw_modal, modal_layout, ModalFocus, ModalOutcome, ModalSpec, ModalState, ModalTone,
};
pub use scroll::{scrollbar, scrollbar_thumb_rect, ScrollViewport, MIN_THUMB_HEIGHT};
pub use segmented::{
    draw_segmented, segment_rects, segmented_hit_rect, SegmentedState, SEGMENT_MAX, SEGMENT_MIN,
};
pub use toast::{
    draw_toasts, ToastItem, ToastStack, MAX_VISIBLE_TOASTS, TOAST_FADE_OUT, TOAST_HOLD,
    TOAST_SLIDE_IN,
};
pub use toggle::{draw_toggle, toggle_hit_rect, ToggleState, TOGGLE_HEIGHT, TOGGLE_WIDTH};

use mw_items::{ItemRegistry, ItemStack};

use crate::draw::{Align, Color, DrawList, FontStyle, Rect};
use crate::pixel::{raised, sunken, RAISED, SUNKEN};
use crate::skin::Look;
use crate::theme::*;
mod text_width_ops;
pub use text_width_ops::draw_focus_ring;
pub use text_width_ops::grid_rects;
pub use text_width_ops::grid_width;
pub use text_width_ops::nav_grid;
pub use text_width_ops::text_width;
pub use text_width_ops::text_width_at;
pub use text_width_ops::tooltip_lines;
pub(crate) use text_width_ops::{wrap, wrap_at};

/// 绘制标准面板底板（使用默认 `"panel"` 皮肤槽位）。
pub fn panel(out: &mut DrawList, rect: Rect, title: &str) {
    panel_with_skin(out, rect, title, "panel");
}

/// 按指定皮肤槽位（如 `"panel_workbench"`）绘制面板底板并在贴图缺失时无缝回退。
pub fn panel_with_skin(out: &mut DrawList, rect: Rect, title: &str, element: &'static str) {
    out.skin(element, rect, |out| {
        if out.look.palette().is_some() {
            raised(out, rect, RAISED);
        } else {
            out.fill(rect, PANEL);
            out.frame(rect, PANEL_EDGE, 2.0);
            out.frame(rect.inset(2.0), PANEL_LIGHT, 1.0);
        }
    });
    if !title.is_empty() {
        out.text(
            rect.x + PAD,
            rect.y + 6.0,
            title,
            TITLE_SIZE,
            ACCENT,
            Align::Left,
        );
    }
}

/// 物品数量角标，只在多于一件时显示。
pub fn count_label(out: &mut DrawList, rect: Rect, count: u32) {
    if count > 1 {
        let at = (rect.right() - 2.0, rect.bottom() - 13.0);
        count_text(out, at, &count.to_string(), TEXT_SIZE + 1.0);
    }
}

/// 右对齐的格子数量：白字带阴影，深浅两种底上都看得清。
pub(crate) fn count_text(out: &mut DrawList, at: (f32, f32), label: &str, size: f32) {
    let style = if out.look == Look::Glass {
        FontStyle::MonoNumeric
    } else {
        FontStyle::Regular
    };
    // 四周描反色边：浅色外观下字是深的、边是浅的，深色物品图上也看得清。
    let shade = if out.look == Look::Light {
        Color::rgb(0xf6f8fa) // 不在换色表里，原样画出的浅边
    } else {
        Color::rgb(0x23252b)
    };
    for (dx, dy) in [(1.0, 1.0), (-1.0, 0.0), (0.0, -1.0), (1.0, 0.0), (0.0, 1.0)] {
        out.styled_text(
            at.0 + dx,
            at.1 + dy,
            label,
            size,
            style,
            None,
            shade,
            Align::Right,
        );
    }
    // styled_text 不换色，浅色外观的深字要在这里换。
    let ink = if out.look == Look::Light {
        out.look.text(TEXT)
    } else {
        TEXT
    };
    out.styled_text(at.0, at.1, label, size, style, None, ink, Align::Right);
}

/// 工具与护甲耐久条：仅在已损耗且未完全损坏时于格子底部绘制。
pub fn durability_bar(out: &mut DrawList, reg: &ItemRegistry, rect: Rect, stack: ItemStack) {
    let Some((rem, max)) = reg
        .tool_durability(stack)
        .or_else(|| reg.armor_durability(stack))
    else {
        return;
    };
    if max == 0 || rem >= max {
        return;
    }
    let bar = Rect::new(
        rect.x + 4.0,
        rect.bottom() - 4.0,
        (rect.w - 8.0).max(0.0),
        3.0,
    );
    let color = if u64::from(rem) * 2 > u64::from(max) {
        GOOD
    } else if u64::from(rem) * 5 >= u64::from(max) {
        ENERGY
    } else {
        WARN
    };
    let frac = (rem as f32 / max as f32).clamp(0.0, 1.0);
    out.fill(bar, PANEL_EDGE);
    out.fill(Rect::new(bar.x, bar.y, bar.w * frac, bar.h), color);
}

pub fn slot(
    out: &mut DrawList,
    reg: &ItemRegistry,
    rect: Rect,
    stack: Option<ItemStack>,
    hover: bool,
    mark: bool,
) {
    let elem = if mark {
        "slot_selected"
    } else if hover {
        "slot_hover"
    } else {
        "slot"
    };
    out.skin(elem, rect, |out| {
        if out.look.palette().is_some() {
            let mut style = SUNKEN;
            if hover {
                style.fill = crate::skin::SLOT_LIT;
            }
            sunken(out, rect, style);
            if mark {
                out.frame(rect, ACCENT, 2.0);
            }
        } else {
            out.fill(rect, if hover { SLOT_HOVER } else { SLOT });
            out.frame(
                rect,
                if mark { ACCENT } else { PANEL_EDGE },
                if mark { 2.0 } else { 1.0 },
            );
        }
    });
    if let Some(s) = stack {
        out.item(rect.inset(5.0), s.item, Color::rgb(reg.get(s.item).color));
        durability_bar(out, reg, rect, s);
        count_label(out, rect, s.count);
    }
    let item_label = if out.wants_semantics() {
        stack.map(|s| crate::i18n::item_def_name(reg.get(s.item)))
    } else {
        None
    };
    crate::draw::hint_slot(
        out,
        rect,
        stack.map(|s| (s.item.0, s.count)),
        item_label.as_deref(),
        hover,
        mark,
    );
}

/// 横向量表：0 至 1 的填充比例，颜色由调用方给出。
pub fn bar(out: &mut DrawList, rect: Rect, fraction: f32, color: Color) {
    out.skin("bar_bg", rect, |out| {
        out.fill(rect, SLOT);
    });
    let f = fraction.clamp(0.0, 1.0);
    out.fill(Rect::new(rect.x, rect.y, rect.w * f, rect.h), color);
    out.frame(rect, PANEL_EDGE, 1.0);
}

/// 鼠标旁的名称提示，右下角放不下时翻到左上。
pub fn tooltip(out: &mut DrawList, text: &str, x: f32, y: f32, screen: (f32, f32)) {
    tooltip_lines(out, &[text], x, y, screen);
}

#[cfg(test)]
mod std_interaction_tests;
#[cfg(test)]
mod std_tests;
#[cfg(test)]
mod tests;

#[cfg(test)]
mod count_tests {
    use super::*;
    use crate::draw::DrawCmd;

    #[test]
    fn light_look_draws_dark_digits_over_a_light_edge() {
        let mut out = DrawList {
            look: Look::Light,
            ..DrawList::default()
        };
        count_text(&mut out, (20.0, 20.0), "64", 13.0);
        let colors: Vec<Color> = out
            .cmds
            .iter()
            .filter_map(|c| match c {
                DrawCmd::Text { color, .. } => Some(*color),
                _ => None,
            })
            .collect();
        assert_eq!(colors.last(), Some(&Look::Light.text(TEXT)));
        assert_ne!(colors.last(), Some(&colors[0]));
    }
}
