//! 标准模态确认框的布局与绘制实现（E4 海拔，零发声）。

use crate::draw::{Align, DrawList, FontStyle, Rect};
use crate::skin::Look;
use crate::tokens::{Breakpoint, Elevation, Radius, FONT_BODY, FONT_H2, TOUCH_TARGET_MIN};
use crate::widgets::button::{draw_button, ButtonOptions, ButtonState, ButtonVariant};

use super::{ModalFocus, ModalSpec, ModalState, ModalTone};

/// 计算模态框卡片、取消按钮与确认按钮矩形。
pub fn modal_layout(viewport: Rect, breakpoint: Breakpoint) -> (Rect, Rect, Rect) {
    let margin = if breakpoint == Breakpoint::Compact {
        10.0
    } else {
        24.0
    };
    let card_w = (viewport.w - margin * 2.0)
        .clamp(120.0, 380.0)
        .min(viewport.w);
    let btn_h = if breakpoint == Breakpoint::Compact {
        TOUCH_TARGET_MIN
    } else {
        32.0
    };
    let card_h = (btn_h + 116.0)
        .min((viewport.h - margin * 2.0).max(btn_h + 48.0))
        .min(viewport.h);
    let card = Rect::new(
        viewport.x + (viewport.w - card_w) * 0.5,
        viewport.y + (viewport.h - card_h) * 0.5,
        card_w,
        card_h,
    );
    let pad = 16.0;
    let gap = 10.0;
    let btn_w = ((card.w - pad * 2.0 - gap) * 0.5).max(40.0);
    let by = card.bottom() - pad - btn_h;
    let cancel_r = Rect::new(card.x + pad, by, btn_w, btn_h);
    let confirm_r = Rect::new(cancel_r.right() + gap, by, btn_w, btn_h);
    (card, cancel_r, confirm_r)
}

/// 绘制标准模态确认框（E4 海拔，零发声）。
pub fn draw_modal(
    out: &mut DrawList,
    viewport: Rect,
    spec: &ModalSpec<'_>,
    state: &ModalState,
    reduced_motion: bool,
) {
    if !state.open || viewport.w <= 0.0 || viewport.h <= 0.0 {
        return;
    }
    let tokens = out.look.tokens();
    let radius = if out.look == Look::Classic {
        Radius::R0.corners()
    } else {
        Radius::R3.corners()
    };
    let alpha_t = if reduced_motion {
        1.0
    } else {
        state.anim.value().clamp(0.0, 1.0)
    };
    let scrim_a = (tokens.bg_scrim.3 as f32 * alpha_t).round() as u8;
    out.fill(viewport, tokens.bg_scrim.with_alpha(scrim_a));

    let (mut card, mut cancel_r, mut confirm_r) = modal_layout(viewport, spec.breakpoint);
    let offset_y = if reduced_motion {
        0.0
    } else {
        (1.0 - alpha_t) * 6.0
    };
    card.y += offset_y;
    cancel_r.y += offset_y;
    confirm_r.y += offset_y;

    out.skin("panel_modal", card, |out| {
        if out.look != Look::Classic {
            if let Some(sh) = Elevation::E4.shadow(radius) {
                out.shadow(card, sh);
            }
        }
        out.fill_rounded(card, radius, tokens.surface_elevated);
        if out.look != Look::Classic {
            out.highlight_edge(card, radius, tokens.border_highlight);
        }
        out.frame_rounded(card, radius, tokens.border_default, 1.0);
    });

    // 顶部强调条（暖铜或绯红）。
    let stripe_color = match spec.tone {
        ModalTone::Accent => tokens.accent_primary.fg,
        ModalTone::Danger => tokens.func_danger.fg,
    };
    out.fill(
        Rect::new(card.x + 1.0, card.y + 1.0, (card.w - 2.0).max(0.0), 3.0),
        stripe_color,
    );

    out.styled_text(
        card.x + 16.0,
        card.y + 14.0,
        spec.title,
        FONT_H2,
        FontStyle::Semibold,
        Some((card.w - 32.0).max(0.0)),
        tokens.text_primary,
        Align::Left,
    );
    out.styled_text(
        card.x + 16.0,
        card.y + 42.0,
        spec.body,
        FONT_BODY,
        FontStyle::Regular,
        Some((card.w - 32.0).max(0.0)),
        tokens.text_secondary,
        Align::Left,
    );

    draw_button(
        out,
        cancel_r,
        spec.cancel_label,
        &ButtonOptions {
            variant: ButtonVariant::Secondary,
            state: ButtonState {
                hover: state.hover == Some(ModalFocus::Cancel),
                focused: state.focus == ModalFocus::Cancel,
                ..ButtonState::default()
            },
            reduced_motion,
            breakpoint: spec.breakpoint,
            ..ButtonOptions::default()
        },
    );
    let confirm_variant = match spec.tone {
        ModalTone::Accent => ButtonVariant::Primary,
        ModalTone::Danger => ButtonVariant::Danger,
    };
    draw_button(
        out,
        confirm_r,
        spec.confirm_label,
        &ButtonOptions {
            variant: confirm_variant,
            state: ButtonState {
                hover: state.hover == Some(ModalFocus::Confirm),
                focused: state.focus == ModalFocus::Confirm,
                ..ButtonState::default()
            },
            reduced_motion,
            breakpoint: spec.breakpoint,
            ..ButtonOptions::default()
        },
    );
}
