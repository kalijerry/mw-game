//! 合成终端窗口的绘制：精密冷钢外壳、真实液色流体格、阈值盘占用条、图标侧栏与悬停提示。

use mw_items::{ItemRegistry, PlayerInv};

use super::*;
use crate::draw::{Align, Color, DrawList, FontStyle, IconKind};
use crate::metal::{
    grouped, metal_bar, metal_panel, scrollbar, short_count, side_icon_button, slot_radius,
    threshold_color, well,
};
use crate::recipe_window::fluid_color;
use crate::tips::stack_lines;
use crate::tokens::FONT_MICRO;
use crate::widgets::{durability_bar, text_field, tooltip_lines};

impl VaultScreen {
    /// 设置流体条目编号到稳定流体标识的映射，供格子复用 `recipe_window::fluid_color`。
    pub fn set_fluid_keys(&mut self, keys: HashMap<u32, String>) {
        self.fluid_keys = keys;
    }

    pub(super) fn fluid_key_of<'a>(&'a self, row: &'a VaultRow) -> &'a str {
        self.fluid_keys
            .get(&row.key)
            .map_or(row.name.as_str(), String::as_str)
    }

    pub fn draw(&self, items: &ItemRegistry, player: &PlayerInv, out: &mut DrawList) {
        let tokens = out.look.tokens();
        out.fill(
            Rect::new(0.0, 0.0, self.size.0, self.size.1),
            tokens.bg_scrim,
        );
        metal_panel(out, self.rect, &crate::i18n::tr("ui.vault.title"));
        let hover = |r: Rect| r.contains(self.pointer.0, self.pointer.1);
        self.draw_search(out);
        let (tab_key, tab_icon, tab_on) = match self.query.tab {
            VaultTab::Both => ("ui.vault.tab.all", IconKind::Vault, false),
            VaultTab::Items => ("ui.vault.tab.items", IconKind::Process, true),
            VaultTab::Fluids => ("ui.vault.tab.fluids", IconKind::Fluid, true),
        };
        let (sort_key, sort_icon, sort_on) = match self.query.sort {
            VaultSort::Name => ("ui.vault.side.name", IconKind::Search, false),
            VaultSort::Count => ("ui.vault.side.count", IconKind::Logistics, true),
        };
        let (dir_key, dir_icon, dir_on) = if self.query.descending {
            ("ui.vault.side.desc", IconKind::ArrowDown, true)
        } else {
            ("ui.vault.side.asc", IconKind::ArrowUp, false)
        };
        let side_items = [
            (tab_icon, tab_key, tab_on),
            (sort_icon, sort_key, sort_on),
            (dir_icon, dir_key, dir_on),
        ];
        for (i, (icon, key, on)) in side_items.iter().enumerate() {
            let r = self.side_rect(i);
            side_icon_button(out, r, *icon, &crate::i18n::tr(key), hover(r), *on);
        }
        let jobs = self.side_rect(JOBS_BUTTON);
        side_icon_button(
            out,
            jobs,
            IconKind::Refresh,
            &crate::i18n::tr("ui.vault.side.jobs"),
            hover(jobs),
            false,
        );
        self.draw_dispatch_button(out);
        for i in 0..COLS * self.lines {
            let r = self.cell_rect(i);
            well(out, r, hover(r) && self.row_at(i).is_some());
            if let Some(row) = self.row_at(i) {
                self.draw_row(out, items, r, row);
            }
        }
        // 不用翻页时滑条不画，留一条空槽，右边不至于空着一块。
        if self.total_rows() <= self.lines {
            well(out, self.track(), false);
        }
        scrollbar(out, self.track(), self.first, self.total_rows(), self.lines);
        self.draw_disks(out);
        self.draw_craft(items, out);
        self.draw_bag(items, player, out);
        if player.cursor.0.is_none() && !self.dispatch_modal_open() {
            self.draw_tip(items, out);
        }
        self.draw_held(items, player, out);
        self.draw_dispatch_modal(items, out);
    }

    /// 标题栏右侧的盘占用：微型阈值变色进度条（>85% 琥珀、满盘绯红）+ 等宽读数。
    fn draw_disks(&self, out: &mut DrawList) {
        let tokens = out.look.tokens();
        let d = self.disks;
        let x = self.rect.x + 100.0;
        let avail_w = (self.rect.right() - PAD - x).max(0.0);
        if d.disks == 0 {
            let text = crate::i18n::tr("ui.vault.no_disk");
            out.styled_text(
                x,
                self.rect.y + 9.0,
                text,
                FONT_MICRO,
                FontStyle::Semibold,
                Some(avail_w),
                tokens.func_danger.fg,
                Align::Left,
            );
            return;
        }
        let byte_frac = if d.cap == 0 {
            1.0
        } else {
            (d.used as f32 / d.cap as f32).clamp(0.0, 1.0)
        };
        let kind_frac = if d.kinds_cap == 0 {
            1.0
        } else {
            (d.kinds as f32 / d.kinds_cap as f32).clamp(0.0, 1.0)
        };
        let bar_c = threshold_color(tokens, byte_frac, 0.85, 1.0, tokens.func_vault.fg);
        let kind_c = threshold_color(tokens, kind_frac, 0.85, 1.0, tokens.func_process.fg);
        let half = ((avail_w - 6.0) * 0.5).max(16.0);
        metal_bar(
            out,
            Rect::new(x, self.rect.y + 20.0, half, 4.0),
            byte_frac,
            bar_c,
        );
        metal_bar(
            out,
            Rect::new(x + half + 6.0, self.rect.y + 20.0, half, 4.0),
            kind_frac,
            kind_c,
        );
        let (used, cap) = (grouped(d.used), grouped(d.cap));
        let (kinds, kinds_cap) = (d.kinds.to_string(), d.kinds_cap.to_string());
        let args = [
            ("used", used.as_str()),
            ("cap", cap.as_str()),
            ("kinds", kinds.as_str()),
            ("kinds_cap", kinds_cap.as_str()),
        ];
        let text = crate::i18n::tr_args("ui.vault.disk_use", &args);
        let full = d.used >= d.cap || d.kinds >= d.kinds_cap;
        let fg = if full {
            tokens.func_danger.fg
        } else if byte_frac >= 0.85 || kind_frac >= 0.85 {
            tokens.func_power.fg
        } else {
            tokens.text_secondary
        };
        out.styled_text(
            x,
            self.rect.y + 7.0,
            text,
            FONT_MICRO,
            FontStyle::MonoNumeric,
            Some(avail_w),
            fg,
            Align::Left,
        );
    }

    fn draw_search(&self, out: &mut DrawList) {
        let sb = self.search_rect();
        let hint = crate::i18n::tr("ui.vault.search_hint");
        let hover = sb.contains(self.pointer.0, self.pointer.1);
        text_field(
            out,
            sb,
            &self.query.search,
            &hint,
            self.search_focused,
            hover,
        );
    }

    fn draw_row(&self, out: &mut DrawList, items: &ItemRegistry, r: Rect, row: &VaultRow) {
        let tokens = out.look.tokens();
        let icon = r.inset(4.0);
        let stack = (!row.fluid).then(|| items.resource_stack(row.key));
        let stack = stack.flatten();
        if let Some(s) = stack {
            out.item(icon, s.item, Color::rgb(items.get(s.item).color));
        } else {
            // 流体复用 recipe_window::fluid_color 同源色表，带顶部液面高光线。
            let liq = icon.inset(2.0);
            let rad = slot_radius(out.look);
            let col = fluid_color(self.fluid_key_of(row));
            out.fill_rounded(liq, rad, col);
            out.fill(
                Rect::new(liq.x + 1.0, liq.y + 1.0, (liq.w - 2.0).max(0.0), 1.5),
                tokens.text_primary.with_alpha(185),
            );
            out.frame_rounded(liq, rad, tokens.border_default, 1.0);
        }
        let label = match (row.fluid, row.count) {
            (_, 0) if row.craftable => crate::i18n::tr("ui.vault.make"),
            (true, n) if n < BUCKET_ML => format!("{n}mL"),
            (true, n) => format!("{}B", short_count(n / BUCKET_ML)),
            // 单件的工具和装备不写“1”，底边留给耐久条。
            (false, 1) if stack.is_some_and(|s| items.max_stack(s.item) == 1) => String::new(),
            (false, n) => short_count(n),
        };
        if !label.is_empty() {
            let plate_r = Rect::new(r.x + 2.0, r.bottom() - 12.5, (r.w - 4.0).max(0.0), 10.5);
            out.fill(plate_r, tokens.surface_recessed.with_alpha(175));
        }
        out.styled_text(
            r.right() - 2.5,
            r.bottom() - 12.0,
            label,
            FONT_MICRO,
            FontStyle::MonoNumeric,
            Some((r.w - 4.0).max(8.0)),
            tokens.text_primary,
            Align::Right,
        );
        if row.craftable {
            let badge = Rect::new(r.x + 2.0, r.y + 2.0, 5.0, 5.0);
            out.fill_rounded(badge, slot_radius(out.look), tokens.func_vault.fg);
            out.frame_rounded(badge, slot_radius(out.look), tokens.border_default, 0.5);
        }
        if let Some(s) = stack {
            durability_bar(out, items, r, s);
        }
    }

    fn draw_tip(&self, items: &ItemRegistry, out: &mut DrawList) {
        let (x, y) = self.pointer;
        if self.craft_tip(items, out) || self.draw_dispatch_tip(out) {
            return;
        }
        if self.side_rect(JOBS_BUTTON).contains(x, y) {
            let tip = crate::i18n::tr("ui.order.title.jobs");
            tooltip_lines(out, &[&tip], x, y, self.size);
            return;
        }
        for i in 0..3 {
            if self.side_rect(i).contains(x, y) {
                let key = ["ui.vault.tip.tab", "ui.vault.tip.sort", "ui.vault.tip.dir"][i];
                tooltip_lines(out, &[&crate::i18n::tr(key)], x, y, self.size);
                return;
            }
        }
        let Some(row) = (0..COLS * self.lines)
            .find(|&i| self.cell_rect(i).contains(x, y))
            .and_then(|i| self.row_at(i))
        else {
            return;
        };
        let amount = if row.fluid {
            format!("{} mL", grouped(row.count))
        } else {
            grouped(row.count)
        };
        let stored = crate::i18n::tr_args("ui.vault.tip.stored", &[("n", &amount)]);
        let hints: &[&str] = if row.fluid {
            &["ui.vault.tip.fluid"]
        } else {
            &["ui.vault.tip.take", "ui.vault.tip.pick"]
        };
        let hints: Vec<_> = hints.iter().map(|key| crate::i18n::tr(key)).collect();
        let order = crate::i18n::tr("ui.vault.tip.order");
        // 带数据的物品把耐久、部件这些一并写出来。
        let detail = match items.resource_stack(row.key) {
            Some(s) if !row.fluid && s.data.is_some() => stack_lines(items, s),
            _ => vec![row.name.clone()],
        };
        let mut lines: Vec<&str> = detail.iter().map(String::as_str).collect();
        lines.push(&stored);
        lines.extend(hints.iter().map(String::as_str));
        if row.craftable {
            lines.push(&order);
        }
        tooltip_lines(out, &lines, x, y, self.size);
    }
}
