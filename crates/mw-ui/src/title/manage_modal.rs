//! 世界管理面板的重命名与危险删除模态框绘制。

use super::manage::{Prompt, WorldManager};
use crate::draw::{Align, DrawList, FontStyle, Rect};
use crate::skin::Look;
use crate::tokens::{Radius, FONT_H2};
use crate::widgets::{
    draw_button, draw_modal, text_field, ButtonOptions, ButtonState, ButtonVariant, ModalSpec,
    ModalTone,
};

impl WorldManager {
    pub(super) fn draw_prompt_overlay(&self, out: &mut DrawList, reduced: bool) {
        match &self.prompt {
            Prompt::None => {}
            Prompt::DeleteConfirm => {
                let (title, body, cancel, confirm) = self.delete_spec_strings();
                let spec = ModalSpec {
                    title: &title,
                    body: &body,
                    cancel_label: &cancel,
                    confirm_label: &confirm,
                    tone: ModalTone::Danger,
                    breakpoint: self.breakpoint(),
                };
                let vp = Rect::new(0.0, 0.0, self.size.0, self.size.1);
                draw_modal(out, vp, &spec, &self.delete_modal, reduced);
            }
            Prompt::Rename { buf } => {
                let tokens = out.look.tokens();
                let bp = self.breakpoint();
                let rad = if out.look == Look::Classic {
                    Radius::R0.corners()
                } else {
                    Radius::R3.corners()
                };
                out.fill(
                    Rect::new(0.0, 0.0, self.size.0, self.size.1),
                    tokens.bg_scrim,
                );
                let (card, field, cancel, confirm) = self.rename_modal_rects();
                out.fill_rounded(card, rad, tokens.surface_elevated);
                out.frame_rounded(card, rad, tokens.border_default, 1.5);
                out.fill(
                    Rect::new(card.x, card.y, card.w, 3.0),
                    tokens.accent_primary.fg,
                );
                out.styled_text(
                    card.x + 16.0,
                    card.y + 14.0,
                    crate::i18n::tr("ui.manage.rename_title"),
                    FONT_H2,
                    FontStyle::Semibold,
                    Some(card.w - 32.0),
                    tokens.text_primary,
                    Align::Left,
                );
                text_field(
                    out,
                    field,
                    buf,
                    "",
                    true,
                    field.contains(self.pointer.0, self.pointer.1),
                );
                let cancel_opts = ButtonOptions {
                    variant: ButtonVariant::Secondary,
                    state: ButtonState {
                        hover: cancel.contains(self.pointer.0, self.pointer.1),
                        ..ButtonState::default()
                    },
                    reduced_motion: reduced,
                    breakpoint: bp,
                    ..ButtonOptions::default()
                };
                draw_button(
                    out,
                    cancel,
                    &crate::i18n::tr("ui.manage.cancel"),
                    &cancel_opts,
                );
                let ok_opts = ButtonOptions {
                    variant: ButtonVariant::Primary,
                    state: ButtonState {
                        hover: confirm.contains(self.pointer.0, self.pointer.1),
                        enabled: !buf.trim().is_empty(),
                        ..ButtonState::default()
                    },
                    reduced_motion: reduced,
                    breakpoint: bp,
                    ..ButtonOptions::default()
                };
                draw_button(
                    out,
                    confirm,
                    &crate::i18n::tr("ui.manage.confirm_rename"),
                    &ok_opts,
                );
            }
        }
    }
}
