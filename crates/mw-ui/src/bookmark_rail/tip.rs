//! 左侧收藏栏悬停提示：条目目标数量、基本缺料摘要、组头操作与快捷键说明。

use mw_items::{BookmarkEntry, BookmarkStore, GroupMode, Inventory, RecipeGroup};

use super::badge::{entry_badge, group_display_name};
use super::layout::{self, RailHit};
use super::{BookmarkRail, CraftabilityBadge};
use crate::draw::DrawList;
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
        inv: &Inventory,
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
        let lines = match hit {
            RailHit::NewGroup => vec![crate::i18n::tr("ui.bookmark.new_group")],
            RailHit::CloseDrawer => vec![crate::i18n::tr("ui.bookmark.drawer_toggle")],
            RailHit::ImportPreset => vec![crate::i18n::tr("ui.bookmark.import")],
            RailHit::UndoDelete => vec![crate::i18n::tr("ui.bookmark.undo")],
            RailHit::GroupChainCraft(_) => vec![crate::i18n::tr("ui.bookmark.chain_craft")],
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
            RailHit::GroupToggle(gid) | RailHit::GroupCount(gid) => {
                store.group(&gid).map(group_tip_lines).unwrap_or_default()
            }
            RailHit::EntryRow(gid, idx) | RailHit::EntryCount(gid, idx) => store
                .group(&gid)
                .and_then(|g| g.entries.get(idx).map(|e| entry_tip_lines(g, e, data, inv)))
                .unwrap_or_default(),
        };
        if !lines.is_empty() {
            let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
            tooltip_lines(out, &refs, x, y, screen);
        }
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
