//! 统一外观的基础交互控件：页签、滑条与输入框。
//!
//! 按钮与滚动条分别拆至 [`super::button`] 与 [`super::scroll`]，此处保持兼容重导出。
//! 全部绘制函数严格零发声；事件辅助函数负责返回 [`UiSound`]。

mod slider;
mod text_field;

pub use super::button::{button, button_state, ButtonState};
pub use super::scroll::scrollbar;
pub use slider::{slider, slider_tick_sound, slider_with_ticks};
pub use text_field::{search_field, text_field};

use crate::draw::{Align, Corners, DrawList, FontStyle, Rect};
use crate::skin::Look;
use crate::theme::*;
use crate::tokens::Radius;
use crate::ui_audio::UiSound;
use crate::widgets::button::draw_double_focus_ring;

/// 页签排列方向。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TabLayout {
    /// 水平顶部页签（顶部圆角 + 底部 2px 强调条）。
    #[default]
    Horizontal,
    /// 左侧栏导航页签（左侧 3px 强调条 + 浮起衬底）。
    Sidebar,
}

/// 切换页签时产出语义音效（仅实际切换时发声）。
pub fn tab_sound(changed: bool) -> Option<UiSound> {
    changed.then_some(UiSound::Tab)
}

/// 通用页签：选中态带底色抬升与底部强调条，悬停与未选中清晰区分。
pub fn tab(out: &mut DrawList, rect: Rect, label: &str, active: bool, hover: bool) {
    let (bg, border, border_w, fg) = if active {
        (PANEL_LIGHT, PANEL_LIGHT, 1.0, TEXT)
    } else if hover {
        (SLOT_HOVER, ACCENT, 1.0, TEXT)
    } else {
        (SLOT, PANEL_EDGE, 1.0, TEXT_DIM)
    };
    out.skin(if active { "tab_active" } else { "tab" }, rect, |out| {
        out.fill(rect, bg);
        out.frame(rect, border, border_w);
        if active && rect.h >= 3.0 {
            out.fill(Rect::new(rect.x, rect.bottom() - 3.0, rect.w, 3.0), ACCENT);
        }
    });
    out.text(
        rect.x + rect.w / 2.0,
        rect.y + (rect.h - TEXT_SIZE) / 2.0,
        label,
        TEXT_SIZE,
        fg,
        Align::Center,
    );
    crate::draw::hint_tab(out, rect, label, active, true, hover, false);
}

/// 标准页签（支持水平与侧栏两种布局、焦点环与三档外观，零发声）。
#[allow(clippy::too_many_arguments)]
pub fn tab_styled(
    out: &mut DrawList,
    rect: Rect,
    label: &str,
    layout: TabLayout,
    active: bool,
    hover: bool,
    focused: bool,
) {
    if rect.w <= 0.0 || rect.h <= 0.0 {
        return;
    }
    let tokens = out.look.tokens();
    let classic = out.look == Look::Classic;
    let radius = if classic {
        Radius::R0.corners()
    } else {
        match layout {
            TabLayout::Horizontal => Corners::top(Radius::R2.px()),
            TabLayout::Sidebar => Radius::R2.corners(),
        }
    };
    let glass = out.look == Look::Glass;
    let bg = if active && glass {
        tokens.accent_dim
    } else if active {
        tokens.surface_elevated
    } else if hover {
        tokens.surface_elevated.with_alpha(150)
    } else {
        tokens.surface_recessed
    };
    let border = if active && glass {
        tokens.accent_primary.border
    } else if active || hover {
        tokens.border_subtle
    } else {
        tokens.border_default
    };
    out.skin(if active { "tab_active" } else { "tab" }, rect, |out| {
        out.fill_rounded(rect, radius, bg);
        out.frame_rounded(rect, radius, border, 1.0);
        if active && !glass {
            match layout {
                TabLayout::Horizontal if rect.h >= 2.0 => {
                    out.fill(
                        Rect::new(rect.x, rect.bottom() - 2.0, rect.w, 2.0),
                        tokens.accent_primary.fg,
                    );
                }
                TabLayout::Sidebar if rect.w >= 3.0 => {
                    out.fill(
                        Rect::new(rect.x, rect.y, 3.0, rect.h),
                        tokens.accent_primary.fg,
                    );
                }
                _ => {}
            }
        }
    });
    let fg = if active || hover {
        tokens.text_primary
    } else {
        tokens.text_secondary
    };
    let style = if active {
        FontStyle::Semibold
    } else {
        FontStyle::Regular
    };
    let (tx, align, max_w) = match layout {
        TabLayout::Horizontal => (
            rect.x + rect.w * 0.5,
            Align::Center,
            (rect.w - 8.0).max(0.0),
        ),
        TabLayout::Sidebar => (rect.x + 10.0, Align::Left, (rect.w - 14.0).max(0.0)),
    };
    out.styled_text(
        tx,
        rect.y + (rect.h - TEXT_SIZE) * 0.5,
        label,
        TEXT_SIZE,
        style,
        Some(max_w),
        fg,
        align,
    );
    if focused {
        draw_double_focus_ring(out, rect, radius, tokens);
    }
    crate::draw::hint_tab(out, rect, label, active, true, hover, focused);
}
