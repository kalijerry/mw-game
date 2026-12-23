//! 兼容旧签名的通用按钮绘制（`button` / `button_state`）。

use crate::draw::{Align, DrawList, Rect};
use crate::pixel::{pressed, raised, RAISED};
use crate::theme::*;
use crate::tokens::Radius;

use super::{draw_double_focus_ring, ButtonState};

/// 按通用按钮样式绘制，兼容原有签名。
pub fn button(out: &mut DrawList, rect: Rect, label: &str, hover: bool, enabled: bool) {
    button_state(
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

/// 按完整交互状态（悬停/按下/选中/禁用/聚焦）绘制通用按钮，自动适配四种外观。
pub fn button_state(out: &mut DrawList, rect: Rect, label: &str, state: ButtonState) {
    let active_hover = state.hover && state.enabled;
    let active_press = state.pressed && state.enabled;
    let highlight = state.enabled && (active_hover || active_press || state.active);
    let elem = if !state.enabled {
        "button_disabled"
    } else if active_press {
        "button_pressed"
    } else if state.active || active_hover {
        "button_hover"
    } else {
        "button"
    };
    out.skin(elem, rect, |out| {
        if let Some(p) = out.look.palette() {
            if out.look.flat() {
                let bg = if !state.enabled || state.active {
                    p.band
                } else if active_press {
                    p.well
                } else if active_hover {
                    p.well_hover
                } else {
                    p.button
                };
                let border = if highlight { p.accent } else { p.border };
                let width = if highlight { 2.0 } else { 1.0 };
                out.fill(rect, bg);
                out.frame(rect, border, width);
            } else {
                if active_press {
                    pressed(out, rect, RAISED);
                } else {
                    raised(out, rect, RAISED);
                }
                if highlight {
                    out.frame(rect.inset(2.0), p.accent, 2.0);
                }
            }
        } else {
            let bg = if !state.enabled {
                SLOT
            } else if active_press {
                PANEL_EDGE
            } else if state.active || active_hover {
                PANEL_LIGHT
            } else {
                SLOT
            };
            let border = if highlight { ACCENT } else { PANEL_EDGE };
            let width = if state.enabled { 2.0 } else { 1.0 };
            out.fill(rect, bg);
            out.frame(rect, border, width);
        }
    });
    if state.focused && state.enabled {
        let tokens = out.look.tokens();
        draw_double_focus_ring(out, rect, Radius::R0.corners(), tokens);
    }
    let color = if !state.enabled {
        TEXT_DIM
    } else if state.active {
        ACCENT
    } else {
        TEXT
    };
    let dy = if active_press { 1.0 } else { 0.0 };
    out.text(
        rect.x + rect.w / 2.0,
        rect.y + (rect.h - TITLE_SIZE) / 2.0 + dy,
        label,
        TITLE_SIZE,
        color,
        Align::Center,
    );
    crate::draw::hint_button(
        out,
        rect,
        label,
        state.enabled,
        state.focused,
        state.hover,
        state.active,
    );
}
