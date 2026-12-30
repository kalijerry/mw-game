//! 配方窗口的悬停提示、`+` 按钮缺料红框高亮与右键模式快捷菜单。

use mw_items::fill_plan::FillMode;
use mw_items::{ItemId, ItemRegistry};

use super::actions::{tip_text, CardAction};
use super::events::Hit;
use super::layout::layout;
use super::names::{fluid_name, station_name};
use super::{Cell, Page, RecipeWindow};
use crate::draw::{Align, DrawList, Rect};
use crate::inventory_screen::fill::{FillPreview, FillState};
use crate::theme::{ACCENT, PANEL, PANEL_EDGE, PANEL_LIGHT, TEXT, TEXT_SIZE, WARN};

const MENU_W: f32 = 124.0;
const MENU_ROW_H: f32 = 22.0;

const MENU_ITEMS: [(FillMode, &str); 4] = [
    (FillMode::Once, "ui.lookup.fill_once"),
    (FillMode::MaxBatch, "ui.lookup.fill_max"),
    (FillMode::TopUpMissing, "ui.lookup.fill_topup"),
    (FillMode::Partial, "ui.lookup.fill_partial"),
];

fn menu_rect(anchor: (f32, f32), screen: (f32, f32)) -> Rect {
    let h = MENU_ITEMS.len() as f32 * MENU_ROW_H + 4.0;
    let x = anchor.0.min((screen.0 - MENU_W - 4.0).max(0.0));
    let y = anchor.1.min((screen.1 - h - 4.0).max(0.0));
    Rect::new(x, y, MENU_W, h)
}

impl RecipeWindow {
    /// 命中 `+` 按钮右键快捷菜单时返回 `(卡片索引, 填料模式)`。
    pub(crate) fn hit_plus_menu(
        &self,
        screen: (f32, f32),
        at: (f32, f32),
    ) -> Option<(usize, FillMode)> {
        let (card, anchor) = self.plus_menu?;
        let r = menu_rect(anchor, screen);
        if !r.contains(at.0, at.1) {
            return None;
        }
        let row = ((at.1 - r.y - 2.0).max(0.0) / MENU_ROW_H) as usize;
        MENU_ITEMS.get(row).map(|&(mode, _)| (card, mode))
    }

    /// 指针下页签、格子或按钮的提示；悬停 `+` 时高亮缺料红框并列出精确 `have / need`。
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw_tip(
        &self,
        reg: &ItemRegistry,
        area: Rect,
        page: &Page,
        fill: &[Option<FillPreview>],
        pointer: (f32, f32),
        screen: (f32, f32),
        out: &mut DrawList,
    ) {
        if let Some((_, anchor)) = self.plus_menu {
            draw_plus_menu(anchor, pointer, screen, out);
            return;
        }
        let lines = match self.hit(area, page, pointer) {
            Some(Hit::Back) => vec![crate::i18n::tr("ui.lookup.history_back")],
            Some(Hit::Forward) => vec![crate::i18n::tr("ui.lookup.history_forward")],
            Some(Hit::Recovery) => page
                .recovery
                .map(|route| super::recovery::tip(reg, route))
                .unwrap_or_default(),
            Some(Hit::StationTitle) => vec![
                station_name(reg, page.station()),
                crate::i18n::tr("ui.lookup.station_all_hint"),
            ],
            Some(Hit::Tab(i)) => page
                .categories
                .get(i)
                .map(|s| vec![station_name(reg, s)])
                .unwrap_or_default(),
            Some(Hit::Cell(Cell::Item { stack, .. })) => {
                crate::tips::sourced_lines(reg, stack.item)
            }
            Some(Hit::Cell(Cell::Fluid { key, ml })) => vec![
                crate::i18n::tr_args(
                    "ui.lookup.fluid_ml",
                    &[("name", &fluid_name(&key)), ("ml", &ml.to_string())],
                ),
                crate::i18n::tr("ui.tips.source"),
            ],
            Some(Hit::SaveRecipe(_)) => vec![tip_text(CardAction::SaveRecipe)],
            Some(Hit::SaveChain(_)) => vec![tip_text(CardAction::SaveChain)],
            Some(Hit::Chain(_)) => vec![
                crate::i18n::tr("ui.chain.tip.title"),
                crate::i18n::tr("ui.chain.tip.controls"),
            ],
            Some(Hit::Plus(i)) => {
                let Some(Some(preview)) = fill.get(i) else {
                    return;
                };
                highlight_missing_slots(area, page, i, preview, out);
                plus_tip_lines(reg, preview)
            }
            _ => return,
        };
        let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
        crate::widgets::tooltip_lines(out, &lines, pointer.0, pointer.1, screen);
    }
}

fn highlight_missing_slots(
    area: Rect,
    page: &Page,
    card_idx: usize,
    preview: &FillPreview,
    out: &mut DrawList,
) {
    if preview.slot_deficits.is_empty() {
        return;
    }
    let l = layout(area, page);
    let Some(card) = l.cards.get(card_idx) else {
        return;
    };
    let wash = out.look.text(WARN).with_alpha(72);
    for d in &preview.slot_deficits {
        if let Some((rect, _)) = card.cells.get(d.grid_slot) {
            out.fill(rect.inset(1.0), wash);
            out.frame(*rect, WARN, 2.0);
        }
    }
}

fn plus_tip_lines(reg: &ItemRegistry, preview: &FillPreview) -> Vec<String> {
    if let Some(selected) = preview.machine_selected {
        let key = if selected {
            "ui.lookup.selected_machine_recipe"
        } else {
            "ui.lookup.select_machine_recipe"
        };
        return vec![crate::i18n::tr(key)];
    }
    let mut lines = Vec::new();
    match preview.state {
        FillState::NeedsBench => {
            lines.push(crate::i18n::tr("ui.lookup.fill_bench"));
            return lines;
        }
        FillState::InventoryFull => {
            lines.push(crate::i18n::tr("ui.lookup.fill_full"));
            return lines;
        }
        FillState::Ready => {
            lines.push(crate::i18n::tr_args(
                "ui.lookup.fill_batch",
                &[("batches", &preview.batches.to_string())],
            ));
        }
        FillState::Partial | FillState::Blocked => {
            lines.push(crate::i18n::tr("ui.lookup.fill_missing_head"));
        }
    }
    let mut seen: Vec<ItemId> = Vec::new();
    for d in &preview.slot_deficits {
        if seen.contains(&d.item) {
            continue;
        }
        seen.push(d.item);
        let name = crate::i18n::item_def_name(reg.get(d.item));
        let chain = preview.chain_craftable_slots.contains(&d.grid_slot);
        let key = if chain {
            "ui.lookup.fill_deficit_chain"
        } else {
            "ui.lookup.fill_deficit"
        };
        lines.push(crate::i18n::tr_args(
            key,
            &[
                ("name", &name),
                ("have", &d.have.to_string()),
                ("need", &d.need.to_string()),
            ],
        ));
    }
    lines.push(crate::i18n::tr("ui.lookup.fill_mods"));
    lines
}

fn draw_plus_menu(anchor: (f32, f32), pointer: (f32, f32), screen: (f32, f32), out: &mut DrawList) {
    let r = menu_rect(anchor, screen);
    out.fill(r, PANEL);
    out.frame(r, PANEL_EDGE, 1.0);
    for (idx, &(_, key)) in MENU_ITEMS.iter().enumerate() {
        let row = Rect::new(
            r.x + 2.0,
            r.y + 2.0 + idx as f32 * MENU_ROW_H,
            r.w - 4.0,
            MENU_ROW_H,
        );
        if row.contains(pointer.0, pointer.1) {
            out.fill(row, PANEL_LIGHT);
            out.frame(row, ACCENT, 1.0);
        }
        out.text(
            row.x + 6.0,
            row.y + 4.0,
            crate::i18n::tr(key),
            TEXT_SIZE - 1.0,
            TEXT,
            Align::Left,
        );
    }
}
