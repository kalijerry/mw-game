//! 4 变体 × 5 态标准按钮控件与兼容旧签名入口。
//!
//! 全部绘制函数严格零发声；事件处理辅助函数负责返回 [`UiSound`]。

mod legacy;
pub use legacy::{button, button_state};
pub(crate) use legacy::{desaturate, draw_double_focus_ring, expand_hitbox, lerp_color};

use crate::anim::SETTLE_EPSILON;
use crate::draw::{Align, Color, DrawList, FontStyle, GradientDir, Rect};
use crate::skin::Look;
use crate::tokens::{Breakpoint, Radius, ThemeTokens, FONT_CAPTION, FONT_TITLE, TOUCH_TARGET_MIN};
use crate::ui_audio::UiSound;

/// 标准按钮语义变体。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ButtonVariant {
    /// 主行动按钮：暖铜实底 + `text_on_accent` 反色文字。
    Primary,
    /// 次级按钮：板岩/钢板底 + 描边 + 左上 1px 高光边。
    #[default]
    Secondary,
    /// 幽灵按钮：常态透明底，悬停浮现微衬底。
    Ghost,
    /// 危险按钮：绯红警示边框/浅底，用于删档、销毁与急停。
    Danger,
}

/// 按钮的交互状态，供通用按钮与金属按钮共用。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ButtonState {
    /// 指针悬停在按钮上。
    pub hover: bool,
    /// 按钮正在被按下。
    pub pressed: bool,
    /// 按钮处于选中/开启态。
    pub active: bool,
    /// 是否可交互。
    pub enabled: bool,
    /// 是否持有键盘或手柄焦点。
    pub focused: bool,
}

impl Default for ButtonState {
    fn default() -> Self {
        Self {
            hover: false,
            pressed: false,
            active: false,
            enabled: true,
            focused: false,
        }
    }
}

/// 标准按钮绘制选项（含动效权重、减弱动态效果与响应式断点）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ButtonOptions {
    /// 语义变体。
    pub variant: ButtonVariant,
    /// 交互状态。
    pub state: ButtonState,
    /// 悬停柔光过渡权重（`0.0..=1.0`，对应 90ms）。
    pub hover_t: f32,
    /// 按压下沉过渡权重（`0.0..=1.0`，对应 60ms）。
    pub press_t: f32,
    /// 开启「减弱动态效果」时跳过插值并直接输出终态。
    pub reduced_motion: bool,
    /// 当前布局断点（`Compact` 下命中热区扩展至 ≥ 44pt）。
    pub breakpoint: Breakpoint,
}

impl Default for ButtonOptions {
    fn default() -> Self {
        Self {
            variant: ButtonVariant::Secondary,
            state: ButtonState::default(),
            hover_t: 0.0,
            press_t: 0.0,
            reduced_motion: false,
            breakpoint: Breakpoint::Standard,
        }
    }
}

/// 返回按钮的有效命中热区（`Compact` 断点下保证 ≥ 44×44pt）。
pub fn button_hit_rect(rect: Rect, breakpoint: Breakpoint) -> Rect {
    expand_hitbox(rect, breakpoint, TOUCH_TARGET_MIN)
}

/// 处理按钮点击并返回是否允许触发以及对应语义音效。
///
/// 禁用态拒绝交互并返回 [`UiSound::Denied`]。
pub fn button_activate(enabled: bool) -> (bool, UiSound) {
    if enabled {
        (true, UiSound::Click)
    } else {
        (false, UiSound::Denied)
    }
}

fn button_colors(
    tokens: &ThemeTokens,
    variant: ButtonVariant,
    state: ButtonState,
    hover_w: f32,
    press_w: f32,
) -> (Color, Color, Color, f32) {
    let (base_bg, hover_bg, border, fg, bw) = match variant {
        ButtonVariant::Primary => (
            tokens.accent_primary.fg,
            lerp_color(tokens.accent_primary.fg, tokens.text_primary, 0.14),
            tokens.accent_primary.fg,
            tokens.text_on_accent,
            1.0,
        ),
        ButtonVariant::Secondary => (
            tokens.surface_elevated,
            lerp_color(tokens.surface_elevated, tokens.text_primary, 0.08),
            if state.active || hover_w > SETTLE_EPSILON {
                tokens.accent_primary.fg
            } else {
                tokens.border_subtle
            },
            if state.active {
                tokens.accent_primary.fg
            } else {
                tokens.text_primary
            },
            if state.active || hover_w > SETTLE_EPSILON {
                1.5
            } else {
                1.0
            },
        ),
        ButtonVariant::Ghost => (
            tokens.surface_elevated.with_alpha(0),
            tokens.surface_elevated.with_alpha(200),
            if state.active || hover_w > SETTLE_EPSILON {
                tokens.border_subtle
            } else {
                tokens.border_subtle.with_alpha(0)
            },
            if state.active {
                tokens.accent_primary.fg
            } else {
                tokens.text_primary
            },
            1.0,
        ),
        ButtonVariant::Danger => (
            tokens.func_danger.bg,
            tokens.func_danger.fg.with_alpha(220),
            tokens.func_danger.border,
            if hover_w > 0.5 || press_w > 0.5 {
                tokens.text_on_accent
            } else {
                tokens.func_danger.fg
            },
            1.5,
        ),
    };
    let mut bg = lerp_color(base_bg, hover_bg, hover_w);
    if press_w > SETTLE_EPSILON {
        bg = lerp_color(bg, tokens.surface_recessed, press_w * 0.25);
    }
    if !state.enabled {
        return (
            desaturate(base_bg, 0.5),
            desaturate(border, 0.5),
            tokens.text_disabled,
            1.0,
        );
    }
    (bg, border, fg, bw)
}

/// 绘制 4 变体 × 5 态标准按钮（自适应暗/浅/经典外观，零发声）。
pub fn draw_button(out: &mut DrawList, rect: Rect, label: &str, opts: &ButtonOptions) {
    if rect.w <= 0.0 || rect.h <= 0.0 {
        return;
    }
    let mut held = *opts;
    held.state.pressed |= out.held(rect);
    let opts = &held;
    let tokens = out.look.tokens();
    let radius = if out.look == Look::Classic {
        Radius::R0.corners()
    } else if out.look == Look::Glass {
        Radius::R4.corners()
    } else {
        Radius::R2.corners()
    };
    let hover_t = if opts.hover_t.is_finite() {
        opts.hover_t
    } else {
        0.0
    };
    let press_t = if opts.press_t.is_finite() {
        opts.press_t
    } else {
        0.0
    };
    let hover_w = if !opts.state.enabled {
        0.0
    } else if opts.reduced_motion {
        f32::from(opts.state.hover)
    } else {
        hover_t
            .max(if opts.state.hover { 1.0 } else { 0.0 })
            .clamp(0.0, 1.0)
    };
    let press_w = if !opts.state.enabled {
        0.0
    } else if opts.reduced_motion {
        f32::from(opts.state.pressed)
    } else {
        press_t
            .max(if opts.state.pressed { 1.0 } else { 0.0 })
            .clamp(0.0, 1.0)
    };
    // 「玻璃」的禁用按钮一律退成普通底色，不留发灰的强调色块。
    let variant = if out.look == Look::Glass && !opts.state.enabled {
        ButtonVariant::Secondary
    } else {
        opts.variant
    };
    let (bg, border, fg, bw) = button_colors(tokens, variant, opts.state, hover_w, press_w);
    let dy = if press_w >= 0.5 { 1.0 } else { 0.0 };
    let draw_r = Rect::new(rect.x, rect.y + dy, rect.w, rect.h);

    let draw_bg = |out: &mut DrawList| {
        if out.look == Look::Glass && opts.variant == ButtonVariant::Primary && opts.state.enabled {
            let low = lerp_color(bg, tokens.func_process.fg, 1.0 - hover_w * 0.4);
            out.gradient(draw_r, radius, GradientDir::Vertical, bg, low);
        } else {
            out.fill_rounded(draw_r, radius, bg);
        }
        if opts.variant == ButtonVariant::Secondary && opts.state.enabled && press_w < 0.5 {
            out.highlight_edge(draw_r, radius, tokens.border_highlight);
        }
        if border.3 > 0 {
            out.frame_rounded(draw_r, radius, border, bw);
        }
    };
    if let Some(elem) = legacy::button_skin_key(
        opts.variant,
        opts.state.enabled,
        opts.state.active,
        hover_w,
        press_w,
    ) {
        out.skin(elem, draw_r, draw_bg);
    } else {
        draw_bg(out);
    }
    if opts.state.focused && opts.state.enabled {
        draw_double_focus_ring(out, draw_r, radius, tokens);
    }
    let font_size = FONT_TITLE.min(rect.h.max(FONT_CAPTION));
    // 单个符号的小方钮不留边距，不然“+”这类会被裁成空白。
    let pad = if label.chars().count() == 1 { 0.0 } else { 8.0 };
    out.styled_text(
        draw_r.x + draw_r.w * 0.5,
        draw_r.y + (draw_r.h - font_size) * 0.5,
        label,
        font_size,
        FontStyle::Semibold,
        Some((draw_r.w - pad).max(0.0)),
        fg,
        Align::Center,
    );
    let s = opts.state;
    crate::draw::hint_button(out, draw_r, label, s.enabled, s.focused, s.hover, s.active);
}
