//! 下单窗口的绘制：统一工控令牌、比例条（库存/在制/缺口）、平滑订单进度条与卡单语义标签。

use mw_items::ItemRegistry;

use super::*;
use crate::draw::{Align, DrawList, FontStyle};
use crate::metal::{
    grouped, metal_badge, metal_button, metal_button_variant, metal_panel, scrollbar, slot_radius,
    well,
};
use crate::pattern_screen::draw::icon;
use crate::tokens::{FONT_CAPTION, FONT_MICRO};
use crate::widgets::{text_field, tooltip_lines, ButtonState, ButtonVariant};

pub(super) fn item_name(items: &ItemRegistry, item: u32) -> String {
    let known = ((item as usize) < items.len()).then(|| {
        let stack = mw_items::ItemStack::new(mw_items::ItemId(item), 1);
        crate::tips::stack_lines(items, stack).into_iter().next()
    });
    known.flatten().unwrap_or_else(|| format!("#{item}"))
}

impl OrderScreen {
    pub fn draw(&self, items: &ItemRegistry, out: &mut DrawList) {
        let tokens = out.look.tokens();
        out.fill(
            Rect::new(0.0, 0.0, self.size.0, self.size.1),
            tokens.bg_scrim,
        );
        let title = match &self.page {
            OrderPage::Amount => "ui.order.title.amount",
            OrderPage::Plan { .. } => "ui.order.title.plan",
            OrderPage::Jobs(_) => "ui.order.title.jobs",
        };
        metal_panel(out, self.rect, &crate::i18n::tr(title));
        let hover = |r: Rect| r.contains(self.pointer.0, self.pointer.1);
        let back = self.back_rect();
        let back_key = match &self.page {
            OrderPage::Amount => "ui.order.cancel",
            OrderPage::Plan { .. } => "ui.order.back",
            OrderPage::Jobs(_) => "ui.order.close",
        };
        metal_button(out, back, &crate::i18n::tr(back_key), hover(back), true);
        match &self.page {
            OrderPage::Amount => self.draw_amount(items, out),
            OrderPage::Plan {
                lines,
                ready,
                forming_wait,
            } => self.draw_plan(items, lines, *ready, *forming_wait, out),
            OrderPage::Jobs(lines) => self.draw_jobs(items, lines, out),
        }
        if self.rows() > VISIBLE {
            let top = self.row_rect(0);
            let track = Rect::new(top.right() + 2.0, top.y, 6.0, VISIBLE as f32 * ROW - 4.0);
            scrollbar(out, track, self.first, self.rows(), VISIBLE);
        }
    }

    fn draw_amount(&self, items: &ItemRegistry, out: &mut DrawList) {
        let tokens = out.look.tokens();
        let (px, py) = self.pointer;
        let hover = |r: Rect| r.contains(px, py);
        for i in 0..8 {
            let r = self.step_rect(i);
            let sign = if i < 4 { "−" } else { "+" };
            metal_button(out, r, &format!("{sign}{}", STEPS[i % 4]), hover(r), true);
        }
        let item = Rect::new(self.rect.x + 24.0, self.rect.y + 82.0, SLOT_SIZE, SLOT_SIZE);
        well(out, item, hover(item));
        icon(out, items, item, self.item);
        let input = self.input_rect();
        text_field(out, input, &grouped(self.amount), "", true, hover(input));
        out.styled_text(
            self.rect.x + PAD,
            self.rect.y + 164.0,
            item_name(items, self.item),
            FONT_CAPTION,
            FontStyle::Semibold,
            Some(self.rect.w - 148.0),
            tokens.text_primary,
            Align::Left,
        );
        let cap_line = match self.stock {
            Some(have) => format!("{}  ·  ≤{}", grouped(have), grouped(MAX_ORDER)),
            None => format!("≤{}", grouped(MAX_ORDER)),
        };
        out.styled_text(
            self.rect.x + PAD,
            self.rect.y + 182.0,
            cap_line,
            FONT_MICRO,
            FontStyle::MonoNumeric,
            Some(self.rect.w - 148.0),
            tokens.text_secondary,
            Align::Left,
        );
        let next = self.confirm_rect();
        metal_button_variant(
            out,
            next,
            &crate::i18n::tr("ui.order.next"),
            ButtonVariant::Primary,
            ButtonState {
                hover: hover(next),
                ..ButtonState::default()
            },
        );
        let keep = self.keep_rect();
        metal_button(
            out,
            keep,
            &crate::i18n::tr("ui.order.keep"),
            hover(keep),
            true,
        );
        if hover(item) {
            tooltip_lines(out, &[&item_name(items, self.item)], px, py, self.size);
        }
    }

    pub(super) fn row_base(
        &self,
        items: &ItemRegistry,
        row: usize,
        item: u32,
        alert: bool,
        out: &mut DrawList,
    ) -> Rect {
        let tokens = out.look.tokens();
        let r = self.row_rect(row);
        if alert {
            let rad = slot_radius(out.look);
            out.fill_rounded(r, rad, tokens.func_danger.bg);
            out.frame_rounded(r, rad, tokens.func_danger.border, 1.0);
        } else {
            well(out, r, r.contains(self.pointer.0, self.pointer.1));
        }
        let slot = Rect::new(r.x + 2.0, r.y + 1.0, SLOT_SIZE, SLOT_SIZE);
        icon(out, items, slot, item);
        out.styled_text(
            r.x + 42.0,
            r.y + 3.0,
            item_name(items, item),
            FONT_CAPTION,
            FontStyle::Semibold,
            Some((r.w - 120.0).max(40.0)),
            if alert {
                tokens.func_danger.fg
            } else {
                tokens.text_primary
            },
            Align::Left,
        );
        r
    }

    fn draw_plan(
        &self,
        items: &ItemRegistry,
        lines: &[PlanLine],
        ready: bool,
        forming_wait: Option<(u32, u32)>,
        out: &mut DrawList,
    ) {
        let tokens = out.look.tokens();
        if let Some((changes, wait_ms)) = forming_wait {
            let text = crate::i18n::tr_args(
                "ui.order.plan.forming_wait",
                &[
                    ("n", &grouped(u64::from(changes))),
                    ("ms", &grouped(u64::from(wait_ms))),
                ],
            );
            out.styled_text(
                self.rect.x + PAD,
                self.rect.y + 32.0,
                text,
                FONT_MICRO,
                FontStyle::MonoNumeric,
                Some(self.rect.w - 2.0 * PAD),
                tokens.text_secondary,
                Align::Left,
            );
        }
        // 缺料行在绘制时置顶显示，避免被后续正常行挤出视野。
        let mut order: Vec<usize> = (0..lines.len()).collect();
        order.sort_by_key(|&i| lines[i].missing == 0);
        for (row, idx) in order.into_iter().skip(self.first).take(VISIBLE).enumerate() {
            let l = &lines[idx];
            let r = self.row_base(items, row, l.item, l.missing > 0, out);
            let bar_r = Rect::new(r.x + 42.0, r.y + 17.0, (r.w - 50.0).max(40.0), 5.0);
            let total = (l.used + l.made + l.missing).max(1) as f32;
            let rad = slot_radius(out.look);
            out.fill_rounded(bar_r, rad, tokens.surface_base);
            let mut bx = bar_r.x + 1.0;
            let bw = (bar_r.w - 2.0).max(0.0);
            let segs = [
                (l.used, tokens.func_logistics.fg),
                (l.made, tokens.func_process.fg),
                (l.missing, tokens.func_danger.fg),
            ];
            for (n, col) in segs {
                if n > 0 && bw > 0.0 {
                    let sw = (bw * n as f32 / total)
                        .max(2.0)
                        .min((bar_r.right() - 1.0 - bx).max(0.0));
                    out.fill(Rect::new(bx, bar_r.y + 1.0, sw, bar_r.h - 2.0), col);
                    bx += sw;
                }
            }
            out.frame_rounded(bar_r, rad, tokens.border_subtle, 1.0);
            let parts = [
                ("ui.order.plan.used", l.used, tokens.text_secondary),
                ("ui.order.plan.made", l.made, tokens.func_process.fg),
                ("ui.order.plan.missing", l.missing, tokens.func_danger.fg),
            ];
            let mut x = r.x + 42.0;
            for (key, n, color) in parts {
                if n == 0 {
                    continue;
                }
                let text = crate::i18n::tr_args(key, &[("n", &grouped(n))]);
                out.styled_text(
                    x,
                    r.y + 24.0,
                    text,
                    FONT_MICRO,
                    FontStyle::MonoNumeric,
                    Some(88.0),
                    color,
                    Align::Left,
                );
                x += 90.0;
            }
        }
        let start = self.confirm_rect();
        metal_button_variant(
            out,
            start,
            &crate::i18n::tr("ui.order.start"),
            ButtonVariant::Primary,
            ButtonState {
                hover: start.contains(self.pointer.0, self.pointer.1),
                enabled: ready,
                ..ButtonState::default()
            },
        );
        if !ready {
            let warn_r = Rect::new(
                self.rect.x + PAD,
                start.y - 22.0,
                self.rect.w - 2.0 * PAD,
                16.0,
            );
            metal_badge(
                out,
                warn_r,
                &crate::i18n::tr("ui.order.plan.short"),
                tokens.func_danger.fg,
                tokens.func_danger.bg,
                tokens.func_danger.border,
            );
        }
    }
}
