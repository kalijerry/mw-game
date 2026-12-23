//! 库网金属工控交互控件：侧栏按钮、标准按钮映射与统一滚动条复用。

use super::panel::slot_radius;
use crate::draw::{Align, DrawList, FontStyle, IconKind, Rect};
use crate::tokens::{FONT_CAPTION, FONT_MICRO};
use crate::widgets::{draw_button, scroll, ButtonOptions, ButtonState, ButtonVariant};

/// 左侧栏方形按钮（纯文字入口，复用工控语义色与左缘激活条）。
pub fn side_button(out: &mut DrawList, rect: Rect, glyph: &str, hover: bool, on: bool) {
    if rect.w <= 0.0 || rect.h <= 0.0 {
        return;
    }
    let tokens = out.look.tokens();
    let rad = slot_radius(out.look);
    let bg = if on {
        tokens.func_vault.bg
    } else if hover {
        tokens.surface_elevated
    } else {
        tokens.surface_console
    };
    let border = if on {
        tokens.func_vault.fg
    } else if hover {
        tokens.func_vault.border
    } else {
        tokens.border_subtle
    };
    out.fill_rounded(rect, rad, bg);
    if hover || on {
        out.highlight_edge(rect, rad, tokens.border_highlight);
    }
    out.frame_rounded(rect, rad, border, if on { 1.5 } else { 1.0 });
    if on && rect.h > 8.0 {
        out.fill(
            Rect::new(rect.x + 1.0, rect.y + 4.0, 2.0, rect.h - 8.0),
            tokens.func_vault.fg,
        );
    }
    let fg = if on {
        tokens.func_vault.fg
    } else {
        tokens.text_primary
    };
    out.styled_text(
        rect.x + rect.w * 0.5,
        rect.y + (rect.h - FONT_CAPTION) * 0.5,
        glyph,
        FONT_CAPTION,
        FontStyle::Semibold,
        Some((rect.w - 6.0).max(0.0)),
        fg,
        Align::Center,
    );
}

/// 带语义图标徽章的侧栏按钮（用于库网合成终端左侧栏目/排序/方向/订单/清空）。
pub fn side_icon_button(
    out: &mut DrawList,
    rect: Rect,
    icon: IconKind,
    label: &str,
    hover: bool,
    on: bool,
) {
    if rect.w <= 0.0 || rect.h <= 0.0 {
        return;
    }
    let tokens = out.look.tokens();
    let rad = slot_radius(out.look);
    let bg = if on {
        tokens.func_vault.bg
    } else if hover {
        tokens.surface_elevated
    } else {
        tokens.surface_console
    };
    let border = if on {
        tokens.func_vault.fg
    } else if hover {
        tokens.func_vault.border
    } else {
        tokens.border_subtle
    };
    out.fill_rounded(rect, rad, bg);
    if hover || on {
        out.highlight_edge(rect, rad, tokens.border_highlight);
    }
    out.frame_rounded(rect, rad, border, if on { 1.5 } else { 1.0 });
    if on && rect.h > 8.0 {
        out.fill(
            Rect::new(rect.x + 1.0, rect.y + 4.0, 2.0, rect.h - 8.0),
            tokens.func_vault.fg,
        );
    }
    let fg = if on {
        tokens.func_vault.fg
    } else {
        tokens.text_primary
    };
    let icon_sz = 10.0;
    let icon_r = Rect::new(
        rect.x + 4.0,
        rect.y + (rect.h - icon_sz) * 0.5,
        icon_sz,
        icon_sz,
    );
    out.icon(icon_r, icon, fg);
    out.styled_text(
        rect.x + 16.0,
        rect.y + (rect.h - FONT_MICRO) * 0.5,
        label,
        FONT_MICRO,
        FontStyle::Semibold,
        Some((rect.w - 19.0).max(0.0)),
        fg,
        Align::Left,
    );
}

/// 与工控面板风格一致的标准按钮封装（复用了 S04 四变体五态按钮）。
pub fn metal_button(out: &mut DrawList, rect: Rect, label: &str, hover: bool, enabled: bool) {
    metal_button_state(
        out,
        rect,
        label,
        ButtonState {
            hover,
            enabled,
            ..ButtonState::default()
        },
    );
}

/// 带完整交互态（悬停/按下/选中/禁用/焦点）的工控按钮。
pub fn metal_button_state(out: &mut DrawList, rect: Rect, label: &str, state: ButtonState) {
    metal_button_variant(out, rect, label, ButtonVariant::Secondary, state);
}

/// 指定语义变体的工控按钮。
pub fn metal_button_variant(
    out: &mut DrawList,
    rect: Rect,
    label: &str,
    variant: ButtonVariant,
    state: ButtonState,
) {
    draw_button(
        out,
        rect,
        label,
        &ButtonOptions {
            variant,
            state,
            ..ButtonOptions::default()
        },
    );
}

/// 竖向滚动条：直接复用标准控件库 [`scroll::scrollbar`]。
pub fn scrollbar(out: &mut DrawList, track: Rect, first: usize, total: usize, visible: usize) {
    scroll::scrollbar(out, track, first, total, visible, false);
}
