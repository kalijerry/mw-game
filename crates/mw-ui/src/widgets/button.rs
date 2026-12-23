//! 4 变体 × 5 态标准按钮控件与兼容旧签名入口。
//!
//! 全部绘制函数严格零发声；事件处理辅助函数负责返回 [`UiSound`]。

mod legacy;
pub use legacy::{button, button_state};

use crate::anim::SETTLE_EPSILON;
use crate::draw::{Align, Color, Corners, DrawList, FontStyle, Rect};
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
    let tokens = out.look.tokens();
    let radius = if out.look == Look::Classic {
        Radius::R0.corners()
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
    let (bg, border, fg, bw) = button_colors(tokens, opts.variant, opts.state, hover_w, press_w);
    let dy = if press_w >= 0.5 { 1.0 } else { 0.0 };
    let draw_r = Rect::new(rect.x, rect.y + dy, rect.w, rect.h);

    out.fill_rounded(draw_r, radius, bg);
    if opts.variant == ButtonVariant::Secondary && opts.state.enabled && press_w < 0.5 {
        out.highlight_edge(draw_r, radius, tokens.border_highlight);
    }
    if border.3 > 0 {
        out.frame_rounded(draw_r, radius, border, bw);
    }
    if opts.state.focused && opts.state.enabled {
        draw_double_focus_ring(out, draw_r, radius, tokens);
    }
    let font_size = FONT_TITLE.min(rect.h.max(FONT_CAPTION));
    out.styled_text(
        draw_r.x + draw_r.w * 0.5,
        draw_r.y + (draw_r.h - font_size) * 0.5,
        label,
        font_size,
        FontStyle::Semibold,
        Some((draw_r.w - 8.0).max(0.0)),
        fg,
        Align::Center,
    );
    let s = opts.state;
    crate::draw::hint_button(out, draw_r, label, s.enabled, s.focused, s.hover, s.active);
}
