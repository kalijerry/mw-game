//! 通用机柜窗口绘制：结构化总览 KPI 条、单槽算力/功耗占比条与服务器三配件清晰角标。

use mw_items::{ItemId, ItemRegistry};

use super::*;
use crate::draw::{Align, Color, DrawList, FontStyle, IconKind, Rect};
use crate::metal::{metal_bar, metal_panel, slot_radius, well};
use crate::tokens::{FONT_CAPTION, FONT_MICRO};
use crate::widgets::tooltip_lines;

impl CabinetScreen {
    pub fn draw(&self, items: &ItemRegistry, out: &mut DrawList) {
        let tokens = out.look.tokens();
        out.fill(
            Rect::new(0.0, 0.0, self.size.0, self.size.1),
            tokens.bg_scrim,
        );
        metal_panel(out, self.rect, &crate::i18n::tr("ui.cabinet.title"));
        self.draw_overview(out);
        let total_weight = self
            .data
            .slots
            .iter()
            .map(|p| p.iter().filter(|x| x.is_some()).count())
            .sum::<usize>()
            .max(1);
        for (slot, parts) in self.data.slots.iter().enumerate() {
            self.draw_slot_row(items, out, slot, parts, total_weight);
        }
        self.draw_tip(out);
    }

    fn draw_slot_row(
        &self,
        items: &ItemRegistry,
        out: &mut DrawList,
        slot: usize,
        parts: &[Option<CabinetPart>],
        total_weight: usize,
    ) {
        let tokens = out.look.tokens();
        let row = self.row_rect(slot);
        let hover = self.hovered() == Some(slot);
        let rad = slot_radius(out.look);
        let bg = if hover {
            tokens.surface_elevated
        } else {
            tokens.surface_recessed
        };
        let border = if hover {
            tokens.func_vault.border
        } else {
            tokens.border_subtle
        };
        out.skin("panel_inset", row, |out| {
            out.fill_rounded(row, rad, bg);
            out.frame_rounded(row, rad, border, 1.0);
        });
        let filled = parts.iter().filter(|x| x.is_some()).count();
        let lamp_col = if filled == 0 {
            tokens.text_disabled
        } else {
            tokens.func_process.fg
        };
        out.fill_rounded(
            Rect::new(row.x + CELL + 8.0, row.y + 8.0, 4.0, 4.0),
            rad,
            lamp_col,
        );
        let share = filled as f32 / total_weight as f32;
        let bar_x = row.x + CELL + 16.0;
        let bar_w = if parts.len() > 1 {
            (row.right() - 3.0 * (CELL + 4.0) - bar_x - 6.0).max(20.0)
        } else {
            (row.right() - bar_x - 8.0).max(20.0)
        };
        metal_bar(
            out,
            Rect::new(bar_x, row.y + 8.0, bar_w, 5.0),
            share,
            tokens.func_vault.fg,
        );
        let p_share = if filled == 0 {
            0.0
        } else {
            (share * 1.05).clamp(0.0, 1.0)
        };
        metal_bar(
            out,
            Rect::new(bar_x, row.y + 17.0, bar_w, 5.0),
            p_share,
            tokens.func_power.fg,
        );
        let tags = ["", "CPU", "MEM", "SW"];
        for (i, tag) in tags.iter().enumerate().take(parts.len().max(1)) {
            let r = self.cell_rect(slot, i);
            well(out, r, hover);
            match parts.get(i).and_then(|p| p.as_ref()) {
                Some(part) if (part.item as usize) < items.len() => {
                    let color = Color::rgb(items.get(ItemId(part.item)).color);
                    out.item(r.inset(3.0), ItemId(part.item), color);
                }
                _ if !tag.is_empty() => {
                    out.styled_text(
                        r.x + r.w * 0.5,
                        r.y + (r.h - FONT_MICRO + 2.0) * 0.5,
                        *tag,
                        FONT_MICRO - 2.0,
                        FontStyle::MonoNumeric,
                        Some(r.w - 2.0),
                        tokens.text_disabled,
                        Align::Center,
                    );
                }
                _ => {}
            }
        }
    }

    fn draw_overview(&self, out: &mut DrawList) {
        let tokens = out.look.tokens();
        let full = Rect::new(
            self.rect.x + PAD,
            self.rect.y + 30.0,
            WIDTH - 2.0 * PAD,
            26.0,
        );
        let rad = slot_radius(out.look);
        out.skin("panel_inset", full, |out| {
            out.fill_rounded(full, rad, tokens.surface_recessed);
            out.frame_rounded(full, rad, tokens.border_subtle, 1.0);
        });
        let seg_w = full.w / 3.0;
        let kpis = [
            (
                IconKind::Vault,
                format!("+{}", self.data.units),
                tokens.func_vault.fg,
            ),
            (
                IconKind::Process,
                format!("+{}", self.data.order_slots),
                tokens.func_process.fg,
            ),
            (
                IconKind::Power,
                format!("{}W", self.data.power),
                tokens.func_power.fg,
            ),
        ];
        for (i, (icon, val, color)) in kpis.iter().enumerate() {
            let sx = full.x + i as f32 * seg_w;
            if i > 0 {
                out.fill(
                    Rect::new(sx, full.y + 4.0, 1.0, full.h - 8.0),
                    tokens.border_subtle,
                );
            }
            out.icon(Rect::new(sx + 8.0, full.y + 7.0, 12.0, 12.0), *icon, *color);
            out.styled_text(
                sx + 24.0,
                full.y + (full.h - FONT_CAPTION) * 0.5,
                val,
                FONT_CAPTION,
                FontStyle::MonoNumeric,
                Some(seg_w - 28.0),
                tokens.text_primary,
                Align::Left,
            );
        }
    }

    fn draw_tip(&self, out: &mut DrawList) {
        let Some(slot) = self.hovered() else {
            return;
        };
        let parts = &self.data.slots[slot];
        let mut lines: Vec<String> = Vec::new();
        if parts.is_empty() {
            lines.push(crate::i18n::tr("ui.cabinet.empty"));
        }
        let kinds = [
            "",
            "ui.cabinet.cpu",
            "ui.cabinet.memory",
            "ui.cabinet.software",
        ];
        for (i, part) in parts.iter().enumerate() {
            match part {
                Some(p) => lines.push(p.name.clone()),
                None => lines.push(format!("{}: —", crate::i18n::tr(kinds[i.min(3)]))),
            }
        }
        lines.push(crate::i18n::tr("ui.cabinet.hint"));
        let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
        let (x, y) = self.pointer;
        tooltip_lines(out, &refs, x, y, self.size);
    }
}
