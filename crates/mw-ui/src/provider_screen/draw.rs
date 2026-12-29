//! 供料终端绘制：顶部快速过滤栏、分组卡片与已插/总槽数徽标、清晰产耗悬停卡。

use mw_items::{ItemId, ItemRegistry};

use super::*;
use crate::draw::{Align, DrawList, FontStyle};
use crate::metal::{metal_badge, metal_panel, scrollbar, slot_radius, well};
use crate::pattern_screen::draw::icon;
use crate::tokens::FONT_CAPTION;
use crate::widgets::{text_field, tooltip_lines};

impl ProviderScreen {
    pub fn draw(&self, items: &ItemRegistry, out: &mut DrawList) {
        let tokens = out.look.tokens();
        out.fill(
            Rect::new(0.0, 0.0, self.size.0, self.size.1),
            tokens.bg_scrim,
        );
        let title = match &self.home {
            Some(_) => self.groups[0].name.clone(),
            None => crate::i18n::tr("ui.provider.title"),
        };
        metal_panel(out, self.rect, &title);
        if let Some(home) = &self.home {
            for (i, line) in home.lines.iter().enumerate() {
                out.styled_text(
                    self.rect.x + PAD,
                    self.rect.y + 28.0 + i as f32 * super::home::LINE,
                    line,
                    FONT_CAPTION,
                    FontStyle::Regular,
                    Some(self.rect.w - 2.0 * PAD),
                    tokens.text_secondary,
                    Align::Left,
                );
            }
        }

        let sb = self.search_rect();
        if self.home.is_none() {
            let hint = crate::i18n::tr("ui.vault.search_hint");
            text_field(
                out,
                sb,
                &self.search,
                &hint,
                self.search_focused,
                sb.contains(self.pointer.0, self.pointer.1),
            );
        }

        if self.groups.is_empty() {
            let text = crate::i18n::tr("ui.provider.empty");
            out.styled_text(
                self.rect.x + PAD,
                self.rect.y + TOP_Y + 12.0,
                text,
                FONT_CAPTION,
                FontStyle::Regular,
                Some(self.rect.w - 2.0 * PAD),
                tokens.text_secondary,
                Align::Left,
            );
        }
        let hovered = self.hit();
        let rad = slot_radius(out.look);
        for (row, &group_idx) in self
            .filtered
            .iter()
            .skip(self.first)
            .take(VISIBLE)
            .enumerate()
        {
            let g = &self.groups[group_idx];
            let card = self.group_rect(row);
            out.fill_rounded(card, rad, tokens.surface_elevated.with_alpha(120));
            out.frame_rounded(card, rad, tokens.border_subtle, 1.0);

            let total_slots = g.slots.len().min(COLS);
            let filled = g.slots.iter().take(COLS).filter(|c| c.is_some()).count();
            let full = total_slots > 0 && filled >= total_slots;
            let badge_sem = if full {
                tokens.func_power
            } else if filled > 0 {
                tokens.func_vault
            } else {
                tokens.func_process
            };
            let badge_r = Rect::new(card.right() - 44.0, card.y + 3.0, 40.0, 14.0);
            metal_badge(
                out,
                badge_r,
                &format!("{filled}/{total_slots}"),
                badge_sem.fg,
                badge_sem.bg,
                badge_sem.border,
            );
            out.styled_text(
                card.x + 6.0,
                card.y + 4.0,
                &g.name,
                FONT_CAPTION,
                FontStyle::Semibold,
                Some((badge_r.x - card.x - 10.0).max(20.0)),
                tokens.text_primary,
                Align::Left,
            );
            for (s, card_slot) in g.slots.iter().take(COLS).enumerate() {
                let r = self.slot_rect(row, s);
                well(out, r, hovered == Some((group_idx, s)));
                if let Some(&(item, _)) = card_slot.as_ref().and_then(|c| c.outputs.first()) {
                    icon(out, items, r, item);
                } else if let Some((fkey, _)) =
                    card_slot.as_ref().and_then(|c| c.fluid_outputs.first())
                {
                    let c = crate::recipe_window::fluid_color(fkey);
                    crate::recipe_card::draw_recipe_fluid_cell(out, r, c, 0, false);
                }
            }
        }
        if self.home.is_none() {
            let track = Rect::new(
                self.rect.right() - PAD - BAR_W,
                self.rect.y + TOP_Y,
                BAR_W,
                VISIBLE as f32 * GROUP_H - 4.0,
            );
            scrollbar(out, track, self.first, self.filtered.len(), VISIBLE);
        }
        self.draw_tip(items, out);
    }

    fn draw_tip(&self, items: &ItemRegistry, out: &mut DrawList) {
        let Some((group, slot)) = self.hit() else {
            return;
        };
        let g = &self.groups[group];
        let fmt = |&(item, n): &(u32, u64)| {
            let known = (item as usize) < items.len();
            let name = if known {
                crate::i18n::item_def_name(items.get(ItemId(item)))
            } else {
                format!("#{item}")
            };
            format!("  {name} × {n}")
        };
        let fmt_fluid = |(key, ml): &(String, u64)| {
            format!("  {} × {ml} mL", crate::recipe_window::fluid_name(key))
        };
        let mut lines = vec![g.name.clone()];
        match &g.slots[slot] {
            Some(c) => {
                lines.push(crate::i18n::tr("ui.provider.tip.makes"));
                lines.extend(c.outputs.iter().map(fmt));
                lines.extend(c.fluid_outputs.iter().map(fmt_fluid));
                lines.push(crate::i18n::tr("ui.provider.tip.needs"));
                lines.extend(c.inputs.iter().map(fmt));
                lines.extend(c.fluid_inputs.iter().map(fmt_fluid));
                lines.push(crate::i18n::tr("ui.provider.tip.take"));
            }
            None => lines.push(crate::i18n::tr("ui.provider.tip.put")),
        }
        let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
        tooltip_lines(out, &refs, self.pointer.0, self.pointer.1, self.size);
    }
}
