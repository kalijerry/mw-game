//! 从 `order` 拆出：`draw_order`。

use super::*;

impl RouteScreen {
    pub(in super::super) fn draw_order(
        &self,
        out: &mut DrawList,
        order: &Order,
        matched: usize,
        total: usize,
    ) {
        let tokens = out.look.tokens();
        let (apply, cancel) = self.bottom_btns();
        let hover = |r: Rect| r.contains(self.pointer.0, self.pointer.1);
        let (badge_key, badge_icon, badge_sem) = if order.bound {
            (
                "ui.route.order.state_bound",
                IconKind::Check,
                tokens.func_logistics,
            )
        } else {
            (
                "ui.route.order.state_unbound",
                IconKind::Warn,
                tokens.func_power,
            )
        };
        draw_icon_badge(
            out,
            Rect::new(
                self.rect.right() - PAD - 78.0,
                self.rect.y + 4.0,
                78.0,
                17.0,
            ),
            Some(badge_icon),
            &tr(badge_key),
            badge_sem,
            false,
        );
        let (hint, action) = if order.bound {
            ("ui.route.order.hint", "ui.route.order.send")
        } else {
            ("ui.route.order.confirm", "ui.route.order.bind")
        };
        let (x, y) = (self.rect.x + PAD, self.rect.y + 32.0);
        out.styled_text(
            x,
            y,
            tr(hint),
            FONT_CAPTION,
            FontStyle::Regular,
            Some((self.rect.w - 2.0 * PAD).max(40.0)),
            tokens.text_primary,
            Align::Left,
        );
        out.styled_text(
            x,
            y + ROW_H,
            tr("ui.route.order.zone"),
            FONT_MICRO,
            FontStyle::Regular,
            Some((self.rect.w - 2.0 * PAD).max(40.0)),
            tokens.text_secondary,
            Align::Left,
        );
        if order.bound {
            let r = Rect::new(x, y + ROW_H * 2.0, self.rect.w - 2.0 * PAD, ROW_H + 4.0);
            let bp = Breakpoint::from_size(self.rect.w.max(720.0), 720.0);
            let placeholder = tr("ui.widget.picker.search");
            search_field(
                out,
                r,
                &order.typed,
                &placeholder,
                true,
                hover(r),
                &FallbackMeasure,
                bp,
            );
            let cx = if order.typed.is_empty() {
                r.right() - 6.0
            } else {
                r.right() - 24.0
            };
            out.styled_text(
                cx,
                r.y + 5.0,
                format!("{matched}/{total}"),
                FONT_MICRO,
                FontStyle::MonoNumeric,
                None,
                tokens.text_secondary,
                Align::Right,
            );
        }
        let can_send = !order.bound
            || (1..=KEY_MAX).contains(&order.typed.len())
            || (!order.typed.trim().is_empty() && matched > 0);
        draw_console_button(
            out,
            apply,
            &tr(action),
            ButtonVariant::Primary,
            Some(if order.bound {
                IconKind::Logistics
            } else {
                IconKind::Check
            }),
            hover(apply),
            can_send,
        );
        draw_console_button(
            out,
            cancel,
            &tr("ui.label.cancel"),
            ButtonVariant::Secondary,
            Some(IconKind::Close),
            hover(cancel),
            true,
        );
    }
}
