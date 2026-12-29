//! 制图台界面绘制：展示当前编号地图摘要、锁定徽章、三项操作按钮与关闭按钮。

use super::CartographyScreen;
use crate::console_frame::{
    draw_console_button, draw_console_card, draw_console_panel, draw_console_scrim,
};
use crate::draw::{Align, DrawList, FontStyle, IconKind, Rect};
use crate::i18n::{tr, tr_args};
use crate::theme::PAD;
use crate::tokens::{FONT_BODY, FONT_CAPTION, FONT_MICRO};
use crate::widgets::ButtonVariant;

impl CartographyScreen {
    /// 将制图台面板绘入 `out`。
    pub fn draw(&self, out: &mut DrawList) {
        let tokens = out.look.tokens();
        draw_console_scrim(out, self.size);
        draw_console_panel(
            out,
            self.rect,
            &tr("ui.cartography.title"),
            Some(tokens.accent_primary.fg),
        );

        let hover = |r: Rect| r.contains(self.pointer.0, self.pointer.1);
        let card = self.preview_card();
        draw_console_card(out, card, None);

        let v = &self.view;
        let heading = match v.map_id {
            Some(id) => tr_args("ui.cartography.map_title", &[("id", &id.to_string())]),
            None => tr("ui.cartography.hold_map"),
        };
        out.styled_text(
            card.x + 12.0,
            card.y + 10.0,
            heading,
            FONT_BODY,
            FontStyle::Semibold,
            Some(card.w - 92.0),
            tokens.text_primary,
            Align::Left,
        );
        let badge = tr(if v.locked {
            "ui.cartography.locked"
        } else {
            "ui.cartography.dynamic"
        });
        let badge_color = if v.locked {
            tokens.func_power.fg
        } else {
            tokens.func_logistics.fg
        };
        out.icon(
            Rect::new(card.right() - 78.0, card.y + 11.0, 14.0, 14.0),
            if v.locked {
                IconKind::Lock
            } else {
                IconKind::Unlock
            },
            badge_color,
        );
        out.styled_text(
            card.right() - 10.0,
            card.y + 11.0,
            badge,
            FONT_CAPTION,
            FontStyle::Regular,
            None,
            badge_color,
            Align::Right,
        );

        let pct = format!(
            "{:.0}",
            (v.explored_pixels as f32 / (128.0 * 128.0) * 100.0).clamp(0.0, 100.0)
        );
        let meta = tr_args(
            "ui.cartography.meta",
            &[
                ("scale", &v.scale_text()),
                ("pct", &pct),
                ("banners", &v.banner_count.to_string()),
            ],
        );
        out.styled_text(
            card.x + 12.0,
            card.y + 34.0,
            meta,
            FONT_CAPTION,
            FontStyle::MonoNumeric,
            Some(card.w - 24.0),
            tokens.text_secondary,
            Align::Left,
        );
        let ready = |ok: bool| {
            tr(if ok {
                "ui.cartography.ready"
            } else {
                "ui.cartography.missing"
            })
        };
        let mats = tr_args(
            "ui.cartography.mats",
            &[
                ("paper", &ready(v.has_paper)),
                ("empty", &ready(v.has_empty_map)),
                ("glass", &ready(v.has_glass_pane)),
            ],
        );
        out.styled_text(
            card.x + 12.0,
            card.y + 54.0,
            mats,
            FONT_MICRO,
            FontStyle::Regular,
            Some(card.w - 24.0),
            tokens.text_disabled,
            Align::Left,
        );

        let scale_label = match v.next_scale_text() {
            Some(next) => tr_args(
                "ui.cartography.scale_next",
                &[("from", &v.scale_text()), ("to", &next)],
            ),
            None => tr("ui.cartography.scale_max"),
        };
        let specs = [
            (scale_label, IconKind::ArrowUp, v.can_scale_up()),
            (tr("ui.cartography.clone"), IconKind::Copy, v.can_clone()),
            (tr("ui.cartography.lock"), IconKind::Lock, v.can_lock()),
        ];
        let btns = self.op_buttons();
        for (i, ((label, icon, enabled), rect)) in specs.into_iter().zip(btns).enumerate() {
            let variant = if i == self.selected && enabled {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Secondary
            };
            draw_console_button(out, rect, &label, variant, Some(icon), hover(rect), enabled);
        }

        let close = self.close_button();
        draw_console_button(
            out,
            close,
            &tr("ui.cartography.close"),
            ButtonVariant::Secondary,
            Some(IconKind::Close),
            hover(close),
            true,
        );
        out.styled_text(
            self.rect.x + PAD,
            close.y + 6.0,
            tr("ui.cartography.hint"),
            FONT_MICRO,
            FontStyle::Regular,
            None,
            tokens.text_disabled,
            Align::Left,
        );
    }
}
