//! 左侧收藏栏悬停提示：`ChainMode` 分组 BOM 总表（`Shift` 实时缺口对比）与连锁合成预检提示。

use mw_items::bom::{solve_group, BomOptions, IngredientPool};
use mw_items::craft_plan::WorkstationTier;
use mw_items::flow::FlowBook;
use mw_items::{BookmarkEntry, BookmarkStore, GroupMode, Inventory, PlayerInv, RecipeGroup};

use super::badge::{entry_badge, group_display_name};
use super::craft_btn::{format_plan_tip, mode_from_mods, plan_for_entry, plan_for_group};
use super::layout::{self, RailHit};
use super::{BookmarkRail, CraftabilityBadge};
use crate::draw::DrawList;
use crate::flow_view::bom_tip::{draw_bom_tooltip, format_bom_tooltip, TipLine, TipTone};
use crate::input::Modifiers;
use crate::layout_3col::RailMode;
use crate::ui::Data;
use crate::widgets::tooltip_lines;

impl BookmarkRail {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw_tip(
        &self,
        mode: RailMode,
        store: &BookmarkStore,
        data: &Data,
        player: &PlayerInv,
        tier: WorkstationTier,
        screen: (f32, f32),
        touch: bool,
        out: &mut DrawList,
    ) {
        let (x, y) = self.pointer;
        if mode.toggle_rect().is_some_and(|t| t.contains(x, y)) {
            let text = crate::i18n::tr("ui.bookmark.drawer_toggle");
            tooltip_lines(out, &[text.as_str()], x, y, screen);
            return;
        }
        let Some(lay) = self.current_layout(mode, store, touch) else {
            return;
        };
        let Some(hit) = layout::hit_test(&lay, (x, y)) else {
            return;
        };
        let inv = &player.inv;
        let chain_mode = mode_from_mods(Modifiers::shift_only(self.shift_held));
        match hit {
            RailHit::GroupStrip(gid) | RailHit::GroupToggle(gid) | RailHit::GroupCount(gid) => {
                let Some(group) = store.group(&gid) else {
                    return;
                };
                if group.mode == GroupMode::ChainMode && !group.entries.is_empty() {
                    let lines = chain_group_bom_tip(group, store, data, inv, self.shift_held);
                    draw_bom_tooltip(out, &lines, x, y, screen);
                    return;
                }
                let lines = group_tip_lines(group);
                let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
                tooltip_lines(out, &refs, x, y, screen);
            }
            RailHit::GroupChainCraft(gid) => {
                let Some(group) = store.group(&gid) else {
                    return;
                };
                let res = plan_for_group(group, store, data, player, tier, chain_mode);
                let lines = format_plan_tip(&res);
                draw_bom_tooltip(out, &lines, x, y, screen);
            }
            RailHit::EntryCraft(gid, idx) => {
                let Some((group, entry)) = store
                    .group(&gid)
                    .and_then(|g| g.entries.get(idx).map(|e| (g, e)))
                else {
                    return;
                };
                let res = plan_for_entry(group, entry, store, data, player, tier, chain_mode);
                let lines = format_plan_tip(&res);
                draw_bom_tooltip(out, &lines, x, y, screen);
            }
            other => {
                let lines = plain_hit_lines(other, store, data, inv);
                if !lines.is_empty() {
                    let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
                    tooltip_lines(out, &refs, x, y, screen);
                }
            }
        }
    }
}

/// 生成 `ChainMode` 分组悬停色带/组头的扁平原料总表（`shift_diff = true` 时实时标红缺料）。
pub(crate) fn chain_group_bom_tip(
    group: &RecipeGroup,
    store: &BookmarkStore,
    data: &Data,
    inv: &Inventory,
    shift_diff: bool,
) -> Vec<TipLine> {
    let book = FlowBook::new(data.items, data.recipes, &[]);
    let pool = IngredientPool::from_inventory(data.items, inv);
    let summary = solve_group(
        &book,
        data.items,
        group,
        &store.preferred,
        &pool,
        BomOptions::default(),
    );
    let mut lines = format_bom_tooltip(&summary, shift_diff);
    if !shift_diff {
        lines.push(TipLine {
            text: crate::i18n::tr("ui.bookmark.tip.shift_hint"),
            tone: TipTone::Dim,
        });
    }
    lines
}

fn plain_hit_lines(
    hit: RailHit,
    store: &BookmarkStore,
    data: &Data,
    inv: &Inventory,
) -> Vec<String> {
    match hit {
        RailHit::NewGroup => vec![crate::i18n::tr("ui.bookmark.new_group")],
        RailHit::CloseDrawer => vec![crate::i18n::tr("ui.bookmark.drawer_toggle")],
        RailHit::ImportPreset => vec![crate::i18n::tr("ui.bookmark.import")],
        RailHit::UndoDelete => vec![crate::i18n::tr("ui.bookmark.undo")],
        RailHit::GroupPinHud(gid) => {
            let pinned = store.group(&gid).is_some_and(|g| g.pinned_hud);
            vec![crate::i18n::tr(if pinned {
                "ui.bookmark.unpin_hud"
            } else {
                "ui.bookmark.pin_hud"
            })]
        }
        RailHit::GroupExport(_) => vec![crate::i18n::tr("ui.bookmark.export")],
        RailHit::GroupMode(_) => vec![crate::i18n::tr("ui.bookmark.mode.toggle")],
        RailHit::GroupDelete(_) => vec![crate::i18n::tr("ui.bookmark.delete_group")],
        RailHit::GroupDec(_) | RailHit::EntryDec(_, _) => {
            vec![crate::i18n::tr("ui.bookmark.count_dec")]
        }
        RailHit::GroupInc(_) | RailHit::EntryInc(_, _) => {
            vec![crate::i18n::tr("ui.bookmark.count_inc")]
        }
        RailHit::EntryRow(gid, idx) | RailHit::EntryCount(gid, idx) => store
            .group(&gid)
            .and_then(|g| g.entries.get(idx).map(|e| entry_tip_lines(g, e, data, inv)))
            .unwrap_or_default(),
        _ => Vec::new(),
    }
}

fn group_tip_lines(group: &RecipeGroup) -> Vec<String> {
    let key = match group.mode {
        GroupMode::ListMode => "ui.bookmark.mode.list",
        GroupMode::ChainMode => "ui.bookmark.mode.chain",
    };
    vec![
        format!("{} · {}", group_display_name(group), crate::i18n::tr(key)),
        crate::i18n::tr_args(
            "ui.bookmark.tip.batch",
            &[
                ("mult", &group.batch_multiplier.to_string()),
                ("count", &group.entries.len().to_string()),
            ],
        ),
        crate::i18n::tr("ui.bookmark.collapse"),
    ]
}

fn entry_tip_lines(
    group: &RecipeGroup,
    entry: &BookmarkEntry,
    data: &Data,
    inv: &Inventory,
) -> Vec<String> {
    let mut lines = Vec::new();
    if let Some(id) = data.items.id(entry.item_key()) {
        lines.push(crate::i18n::item_def_name(data.items.get(id)));
    }
    let count = match entry {
        BookmarkEntry::PinnedItem { target_count, .. }
        | BookmarkEntry::SavedRecipe { target_count, .. } => *target_count,
    };
    let total = count.saturating_mul(group.batch_multiplier).max(1);
    lines.push(crate::i18n::tr_args(
        "ui.bookmark.tip.target",
        &[("count", &total.to_string())],
    ));
    if let Some(badge) = entry_badge(entry, data, inv, group.batch_multiplier) {
        lines.push(match badge {
            CraftabilityBadge::Craftable => crate::i18n::tr("ui.bookmark.tip.ready"),
            CraftabilityBadge::ChainCraftable => crate::i18n::tr("ui.bookmark.tip.chain_ready"),
            CraftabilityBadge::Missing { have, need } => crate::i18n::tr_args(
                "ui.bookmark.tip.missing",
                &[("have", &have.to_string()), ("need", &need.to_string())],
            ),
        });
    }
    if let BookmarkEntry::SavedRecipe { recipe_id, .. } = entry {
        if let Some(recipe) = data.recipes.get(recipe_id) {
            for ing in recipe.ingredients().into_iter().take(4) {
                let (req, have) = (ing.count.saturating_mul(total), inv.count(ing.item));
                if have < req {
                    let name = crate::i18n::item_def_name(data.items.get(ing.item));
                    lines.push(crate::i18n::tr_args(
                        "ui.bookmark.tip.missing_line",
                        &[("name", &name), ("count", &(req - have).to_string())],
                    ));
                }
            }
        }
    }
    lines.push(crate::i18n::tr("ui.bookmark.tip.controls"));
    lines
}
