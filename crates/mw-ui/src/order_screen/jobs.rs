//! 下单窗口在制订单页绘制：平滑进度条、等宽完成率、语义卡单徽标与悬停瓶颈摘要。

use mw_items::ItemRegistry;

use super::draw::item_name;
use super::*;
use crate::draw::{Align, Color, DrawList, FontStyle};
use crate::metal::{grouped, metal_badge, metal_bar, metal_button};
use crate::tokens::{ThemeTokens, FONT_CAPTION, FONT_MICRO};
use crate::widgets::tooltip_lines;

fn job_tone(tokens: &ThemeTokens, line: &OrderLine) -> (Color, Color, Color) {
    let sem = if line.stuck {
        if line.status == crate::i18n::tr("ui.order.state.no_power")
            || line.status == crate::i18n::tr("ui.order.state.overdue")
        {
            tokens.func_power
        } else {
            tokens.func_danger
        }
    } else if line.status == crate::i18n::tr("ui.order.state.done") {
        tokens.func_logistics
    } else {
        tokens.func_process
    };
    (sem.fg, sem.bg, sem.border)
}

impl OrderScreen {
    pub(super) fn draw_jobs(&self, items: &ItemRegistry, lines: &[OrderLine], out: &mut DrawList) {
        let tokens = out.look.tokens();
        if lines.is_empty() {
            out.styled_text(
                self.rect.x + self.rect.w * 0.5,
                self.rect.y + 100.0,
                crate::i18n::tr("ui.order.none"),
                FONT_CAPTION,
                FontStyle::Regular,
                None,
                tokens.text_secondary,
                Align::Center,
            );
            return;
        }
        let mut hovered_tip: Option<Vec<String>> = None;
        for (row, l) in lines.iter().skip(self.first).take(VISIBLE).enumerate() {
            let r = self.row_base(items, row, l.item, l.stuck, out);
            let frac = self.progress_frac(l);
            let (fg, bg, border) = job_tone(tokens, l);
            let bar_r = Rect::new(r.x + 42.0, r.y + 18.0, (r.w - 114.0).max(40.0), 6.0);
            metal_bar(out, bar_r, frac, fg);
            let progress = format!(
                "×{}  {}/{}",
                grouped(l.qty),
                grouped(l.done),
                grouped(l.total)
            );
            out.styled_text(
                r.x + 42.0,
                r.y + 26.0,
                progress,
                FONT_MICRO,
                FontStyle::MonoNumeric,
                Some(124.0),
                tokens.text_secondary,
                Align::Left,
            );
            if !l.status.is_empty() {
                let badge = Rect::new(r.right() - 134.0, r.y + 24.0, 64.0, 13.0);
                metal_badge(out, badge, &l.status, fg, bg, border);
            }
            let b = self.cancel_rect(row);
            metal_button(
                out,
                b,
                &l.action,
                b.contains(self.pointer.0, self.pointer.1),
                true,
            );
            if r.contains(self.pointer.0, self.pointer.1) {
                let pct = (frac * 100.0).round() as u32;
                let mut tip = vec![
                    format!("{} ×{}", item_name(items, l.item), grouped(l.qty)),
                    format!("{} / {} ({pct}%)", grouped(l.done), grouped(l.total)),
                ];
                if !l.status.is_empty() {
                    tip.push(l.status.clone());
                }
                hovered_tip = Some(tip);
            }
        }
        if let Some(tip) = hovered_tip {
            let refs: Vec<&str> = tip.iter().map(String::as_str).collect();
            tooltip_lines(out, &refs, self.pointer.0, self.pointer.1, self.size);
        }
    }
}
