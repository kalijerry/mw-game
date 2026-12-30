//! 兼容旧签名的通用按钮绘制（`button` / `button_state`）。

use crate::anim::SETTLE_EPSILON;
use crate::draw::{Align, Color, Corners, DrawList, Rect};
use crate::pixel::{pressed, raised, RAISED};
use crate::skin::Look;
use crate::theme::*;
use crate::tokens::{Breakpoint, Radius, ThemeTokens};

use super::{draw_button, ButtonOptions, ButtonState, ButtonVariant};

/// 线性插值两个颜色分量。
pub(crate) fn lerp_color(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| -> u8 { (x as f32 + (y as f32 - x as f32) * t).round() as u8 };
    Color(mix(a.0, b.0), mix(a.1, b.1), mix(a.2, b.2), mix(a.3, b.3))
}

/// 按给定比例（`0.0..=1.0`）降低颜色饱和度，用于禁用态。
pub(crate) fn desaturate(c: Color, amount: f32) -> Color {
    let a = amount.clamp(0.0, 1.0);
    let gray = 0.2126 * c.0 as f32 + 0.7152 * c.1 as f32 + 0.0722 * c.2 as f32;
    let mix = |v: u8| -> u8 { (v as f32 + (gray - v as f32) * a).round().clamp(0.0, 255.0) as u8 };
    Color(mix(c.0), mix(c.1), mix(c.2), c.3)
}

/// 在 `Compact` 断点下以原矩形为中心扩展命中热区至至少 `min_side`。
pub(crate) fn expand_hitbox(rect: Rect, breakpoint: Breakpoint, min_side: f32) -> Rect {
    if breakpoint != Breakpoint::Compact {
        return rect;
    }
    let w = rect.w.max(min_side);
    let h = rect.h.max(min_side);
    Rect::new(
        rect.x - (w - rect.w) * 0.5,
        rect.y - (h - rect.h) * 0.5,
        w,
        h,
    )
}

/// 在目标圆角矩形外侧绘制双层暖铜焦点环。
pub(crate) fn draw_double_focus_ring(
    out: &mut DrawList,
    rect: Rect,
    radius: Corners,
    tokens: &ThemeTokens,
) {
    out.frame_rounded(rect, radius, tokens.border_focus, 2.0);
    let inner_r = Corners::all((radius.tl - 1.5).max(0.0));
    out.frame_rounded(
        rect.inset(2.0),
        inner_r,
        tokens.text_primary.with_alpha(150),
        1.0,
    );
}

/// 按标准按钮语义变体与交互状态选择对应 `SkinSpan` 键名（幽灵按钮保留透明底不贴皮肤）。
pub(super) fn button_skin_key(
    variant: ButtonVariant,
    enabled: bool,
    active: bool,
    hover_w: f32,
    press_w: f32,
) -> Option<&'static str> {
    if variant == ButtonVariant::Ghost {
        return None;
    }
    if !enabled {
        return Some("button_disabled");
    }
    let pressed = press_w >= 0.5;
    let hovered = hover_w > SETTLE_EPSILON || active;
    Some(match (variant, pressed, hovered) {
        (ButtonVariant::Primary, true, _) => "button_primary_pressed",
        (ButtonVariant::Primary, false, true) => "button_primary_hover",
        (ButtonVariant::Primary, false, false) => "button_primary",
        (ButtonVariant::Danger, true, _) => "button_danger_pressed",
        (ButtonVariant::Danger, false, true) => "button_danger_hover",
        (ButtonVariant::Danger, false, false) => "button_danger",
        (ButtonVariant::Secondary, true, _) => "button_pressed",
        (ButtonVariant::Secondary, false, true) => "button_hover",
        (ButtonVariant::Secondary, false, false) => "button",
        (ButtonVariant::Ghost, _, _) => unreachable!(),
    })
}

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
    if out.look == Look::Glass {
        let opts = ButtonOptions {
            state,
            ..ButtonOptions::default()
        };
        draw_button(out, rect, label, &opts);
        return;
    }
    let active_hover = state.hover && state.enabled;
    let active_press = (state.pressed || out.held(rect)) && state.enabled;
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
