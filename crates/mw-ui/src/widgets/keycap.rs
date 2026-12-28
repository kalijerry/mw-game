//! 图形化键盘键帽与通用手柄按键徽章控件。
//!
//! 依据 [`InputPromptMode`] 自动切换键帽（如 `E`、`Tab`、`Shift`）或通用手柄圆/胶囊章
//! （`A`/`B`/`LB`/`RB` 等，无任何第三方品牌标识）。全部绘制函数零发声。

use crate::draw::{Align, DrawList, FontStyle, Rect};
use crate::input::Key;
use crate::keybinds::gamepad::PadButton;
use crate::keybinds::pad_adapter::InputPromptMode;
use crate::measure::TextMeasure;
use crate::skin::Look;
use crate::tokens::{Radius, FONT_CAPTION};

/// 返回适合键帽显示的短标签。
pub fn key_short_label(key: Key) -> &'static str {
    match key {
        Key::Escape => "Esc",
        Key::Inventory => "E",
        Key::Recipes => "R",
        Key::SwapHands => "F",
        Key::Drop => "Q",
        Key::DropStack => "Ctrl+Q",
        Key::Number(1) => "1",
        Key::Number(2) => "2",
        Key::Number(3) => "3",
        Key::Number(4) => "4",
        Key::Number(5) => "5",
        Key::Number(6) => "6",
        Key::Number(7) => "7",
        Key::Number(8) => "8",
        Key::Number(9) => "9",
        Key::Number(_) => "#",
        Key::Left => "←",
        Key::Right => "→",
        Key::Up => "↑",
        Key::Down => "↓",
        Key::Enter => "Enter",
        Key::Tab => "Tab",
        Key::Backspace => "Bksp",
        Key::SelectAll => "Ctrl+A",
        Key::PrevPage => "LB",
        Key::NextPage => "RB",
        Key::BookmarkToggle => "A",
        Key::BookmarkSaveRecipe => "Shift+A",
        Key::BookmarkSaveChain => "Ctrl+Shift+A",
        Key::LookupRecipes => "R",
        Key::LookupUses => "U",
        Key::ChainAutoCraft => "Shift+C",
        Key::ToggleRecipeOverlay => "Ctrl+O",
        Key::LookupBack => "Bksp",
        Key::LookupForward => "Shift+Bksp",
        Key::ContextMenu => "Menu",
    }
}

/// 返回通用手柄按键徽章短标签（方位与功能通用标识，无品牌名）。
pub fn pad_short_label(btn: PadButton) -> &'static str {
    match btn {
        PadButton::South => "A",
        PadButton::East => "B",
        PadButton::West => "X",
        PadButton::North => "Y",
        PadButton::LeftBumper => "LB",
        PadButton::RightBumper => "RB",
        PadButton::LeftTrigger => "LT",
        PadButton::RightTrigger => "RT",
        PadButton::LeftStick => "LS",
        PadButton::RightStick => "RS",
        PadButton::DpadUp => "↑",
        PadButton::DpadDown => "↓",
        PadButton::DpadLeft => "←",
        PadButton::DpadRight => "→",
        PadButton::Select => "≡",
        PadButton::Start => "⊞",
    }
}

/// 绘制微立体键盘键帽（`R1` 浮起小框 + 底部 2px 立体边），返回占用矩形。
pub fn draw_keycap(
    out: &mut DrawList,
    x: f32,
    y: f32,
    label: &str,
    measure: &dyn TextMeasure,
) -> Rect {
    let tokens = out.look.tokens();
    let radius = if out.look == Look::Classic {
        Radius::R0.corners()
    } else {
        Radius::R1.corners()
    };
    let text_w = measure.width(label, FontStyle::Semibold, FONT_CAPTION);
    let w = (text_w + 10.0).max(20.0);
    let h = 20.0;
    let rect = Rect::new(x, y, w, h);

    // 底部 2px 微立体基座边。
    out.fill_rounded(rect, radius, tokens.border_default);
    let top = Rect::new(x, y, w, h - 2.0);
    out.fill_rounded(top, radius, tokens.surface_elevated);
    if out.look != Look::Classic {
        out.highlight_edge(top, radius, tokens.border_highlight);
    }
    out.frame_rounded(top, radius, tokens.border_subtle, 1.0);
    out.styled_text(
        top.x + top.w * 0.5,
        top.y + (top.h - FONT_CAPTION) * 0.5,
        label,
        FONT_CAPTION,
        FontStyle::Semibold,
        Some((top.w - 4.0).max(0.0)),
        tokens.text_primary,
        Align::Center,
    );
    rect
}

/// 绘制通用手柄按键徽章（面键为圆形 `R4` 徽章，肩键/扳机为胶囊 `R2` 徽章），返回占用矩形。
pub fn draw_pad_badge(
    out: &mut DrawList,
    x: f32,
    y: f32,
    btn: PadButton,
    measure: &dyn TextMeasure,
) -> Rect {
    let tokens = out.look.tokens();
    let label = pad_short_label(btn);
    let is_face = matches!(
        btn,
        PadButton::South | PadButton::East | PadButton::West | PadButton::North
    );
    let radius = if out.look == Look::Classic {
        Radius::R0.corners()
    } else if is_face {
        Radius::R4.corners()
    } else {
        Radius::R2.corners()
    };
    let text_w = measure.width(label, FontStyle::Semibold, FONT_CAPTION);
    let h = 20.0;
    let w = if is_face {
        h
    } else {
        (text_w + 10.0).max(24.0)
    };
    let rect = Rect::new(x, y, w, h);

    let (bg, border, fg) = match btn {
        PadButton::South => (
            tokens.func_logistics.bg,
            tokens.func_logistics.border,
            tokens.func_logistics.fg,
        ),
        PadButton::East => (
            tokens.func_danger.bg,
            tokens.func_danger.border,
            tokens.func_danger.fg,
        ),
        PadButton::West => (
            tokens.func_fluid.bg,
            tokens.func_fluid.border,
            tokens.func_fluid.fg,
        ),
        PadButton::North => (
            tokens.func_power.bg,
            tokens.func_power.border,
            tokens.func_power.fg,
        ),
        _ => (
            tokens.surface_elevated,
            tokens.border_subtle,
            tokens.text_primary,
        ),
    };
    out.fill_rounded(rect, radius, bg);
    out.frame_rounded(rect, radius, border, 1.5);
    out.styled_text(
        rect.x + rect.w * 0.5,
        rect.y + (rect.h - FONT_CAPTION) * 0.5,
        label,
        FONT_CAPTION,
        FontStyle::Semibold,
        Some((rect.w - 4.0).max(0.0)),
        fg,
        Align::Center,
    );
    rect
}

/// 按 [`InputPromptMode`] 自动绘制键帽或手柄徽章并附带简短操作说明，返回整体占用矩形。
#[allow(clippy::too_many_arguments)]
pub fn draw_input_prompt(
    out: &mut DrawList,
    x: f32,
    y: f32,
    mode: InputPromptMode,
    key_text: &str,
    pad_btn: PadButton,
    desc: &str,
    measure: &dyn TextMeasure,
) -> Rect {
    let badge = match mode {
        InputPromptMode::KeyboardMouse => draw_keycap(out, x, y, key_text, measure),
        InputPromptMode::Gamepad => draw_pad_badge(out, x, y, pad_btn, measure),
    };
    if desc.is_empty() {
        return badge;
    }
    let tokens = out.look.tokens();
    let dx = badge.right() + 5.0;
    let desc_w = measure.width(desc, FontStyle::Regular, FONT_CAPTION);
    out.styled_text(
        dx,
        y + (badge.h - FONT_CAPTION) * 0.5,
        desc,
        FONT_CAPTION,
        FontStyle::Regular,
        None,
        tokens.text_secondary,
        Align::Left,
    );
    Rect::new(x, y, (dx + desc_w) - x, badge.h)
}
