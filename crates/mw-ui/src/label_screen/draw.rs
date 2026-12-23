//! 管线打标机绘制：顶部实时标签成品铭牌、真实语义矢量图标格与色板芯片。

use super::LabelScreen;
use crate::console_frame::{
    draw_console_button, draw_console_card, draw_console_panel, draw_console_scrim,
};
use crate::draw::{Align, Color, DrawList, FontStyle, IconKind, Rect};
use crate::skin::Look;
use crate::theme::PAD;
use crate::tokens::{Radius, FONT_BODY, FONT_CAPTION, FONT_MICRO};
use crate::widgets::{draw_focus_ring, text_field, ButtonVariant};

/// 调色板图标序号到语义矢量图标的稳定映射表（替代纯数字 `0..N`）。
const LABEL_ICONS: [IconKind; 20] = [
    IconKind::Logistics,
    IconKind::Power,
    IconKind::Fluid,
    IconKind::Process,
    IconKind::Vault,
    IconKind::Gear,
    IconKind::Star,
    IconKind::Lock,
    IconKind::Unlock,
    IconKind::ArrowUp,
    IconKind::ArrowDown,
    IconKind::ArrowLeft,
    IconKind::ArrowRight,
    IconKind::Warn,
    IconKind::Success,
    IconKind::Info,
    IconKind::Search,
    IconKind::Refresh,
    IconKind::Copy,
    IconKind::Check,
];

/// 按图标序号解析对应语义矢量图标。
pub(crate) fn label_icon_kind(index: usize) -> IconKind {
    LABEL_ICONS[index % LABEL_ICONS.len()]
}

impl LabelScreen {
    pub fn draw(&self, out: &mut DrawList) {
        let tokens = out.look.tokens();
        draw_console_scrim(out, self.size);
        draw_console_panel(
            out,
            self.rect,
            &crate::i18n::tr_args("ui.label.title", &[("tag", &self.choice.tag.to_string())]),
            Some(tokens.func_logistics.fg),
        );
        let hover = |r: Rect| r.contains(self.pointer.0, self.pointer.1);
        let swatch = self
            .choice
            .color
            .and_then(|c| self.palette.colors.get(c as usize));
        let tint = swatch.map_or(tokens.func_logistics.fg, |c| Color(c[0], c[1], c[2], 255));

        // 顶部标签成品实时预览铭牌。
        let preview = self.preview_box();
        draw_console_card(out, preview, Some(tint.with_alpha(150)));
        out.fill(
            Rect::new(
                preview.x + 1.0,
                preview.y + 1.0,
                4.0,
                (preview.h - 2.0).max(0.0),
            ),
            tint,
        );
        let preview_icon = label_icon_kind(usize::from(self.choice.icon.unwrap_or(0)));
        out.icon(
            Rect::new(preview.x + 10.0, preview.y + 6.0, 16.0, 16.0),
            preview_icon,
            tint,
        );
        let preview_name = if self.choice.name.trim().is_empty() {
            crate::i18n::tr_args("ui.label.title", &[("tag", &self.choice.tag.to_string())])
        } else {
            self.choice.name.clone()
        };
        out.styled_text(
            preview.x + 32.0,
            preview.y + 6.0,
            preview_name,
            FONT_BODY,
            FontStyle::Semibold,
            Some((preview.w - 86.0).max(40.0)),
            tokens.text_primary,
            Align::Left,
        );
        out.styled_text(
            preview.right() - 8.0,
            preview.y + 8.0,
            format!("#{}", self.choice.tag),
            FONT_MICRO,
            FontStyle::MonoNumeric,
            None,
            tint,
            Align::Right,
        );

        let name = self.name_box();
        let hint = crate::i18n::tr("ui.label.name_hint");
        text_field(out, name, &self.choice.name, &hint, true, hover(name));
        out.styled_text(
            name.right() - 6.0,
            name.y + 5.0,
            format!("{}/{}", self.choice.name.chars().count(), self.name_max),
            FONT_CAPTION,
            FontStyle::MonoNumeric,
            None,
            tokens.text_secondary,
            Align::Right,
        );

        let icons = self.icon_cells();
        out.styled_text(
            self.rect.x + PAD,
            name.bottom() + 2.0,
            crate::i18n::tr("ui.label.icon"),
            FONT_CAPTION,
            FontStyle::Regular,
            None,
            tokens.text_secondary,
            Align::Left,
        );
        let cell_rad = if out.look == Look::Classic {
            Radius::R0.corners()
        } else {
            Radius::R1.corners()
        };
        for (i, r) in icons.iter().enumerate() {
            let on = self.choice.icon == Some(i as u16);
            out.fill_rounded(
                *r,
                cell_rad,
                if on {
                    tint.with_alpha(44)
                } else if hover(*r) {
                    tokens.surface_elevated
                } else {
                    tokens.surface_recessed
                },
            );
            out.frame_rounded(*r, cell_rad, tokens.border_default, 1.0);
            if on {
                draw_focus_ring(out, *r);
            }
            let icon_s = 18.0;
            out.icon(
                Rect::new(
                    r.x + (r.w - icon_s) * 0.5,
                    r.y + (r.h - icon_s) * 0.5,
                    icon_s,
                    icon_s,
                ),
                label_icon_kind(i),
                if on || hover(*r) {
                    tint
                } else {
                    tokens.text_secondary
                },
            );
        }

        let colors = self.color_cells();
        let label_y = colors.first().map_or(self.rect.y, |r| r.y - 16.0);
        out.styled_text(
            self.rect.x + PAD,
            label_y,
            crate::i18n::tr("ui.label.color"),
            FONT_CAPTION,
            FontStyle::Regular,
            None,
            tokens.text_secondary,
            Align::Left,
        );
        for (i, (r, c)) in colors.iter().zip(&self.palette.colors).enumerate() {
            let on = self.choice.color == Some(i as u8);
            out.fill_rounded(*r, cell_rad, tokens.surface_recessed);
            out.fill_rounded(r.inset(4.0), cell_rad, Color(c[0], c[1], c[2], 255));
            out.frame_rounded(*r, cell_rad, tokens.border_default, 1.0);
            if on {
                draw_focus_ring(out, *r);
            }
        }

        let (apply, cancel) = self.buttons();
        draw_console_button(
            out,
            apply,
            &crate::i18n::tr("ui.label.apply"),
            ButtonVariant::Primary,
            Some(IconKind::Check),
            hover(apply),
            true,
        );
        draw_console_button(
            out,
            cancel,
            &crate::i18n::tr("ui.label.cancel"),
            ButtonVariant::Secondary,
            Some(IconKind::Close),
            hover(cancel),
            true,
        );
    }
}
