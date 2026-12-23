//! 左侧收藏栏、配方窗与工艺树共用的连锁合成规划、按钮绘制与 `Shift+C` 目标定位。

use mw_items::bom::{BomRules, BomTarget};
use mw_items::craft_plan::{
    plan_chain_group, plan_chain_recipe, plan_chain_targets, ChainModeKind, CraftPlan,
    PreflightError, WorkstationTier,
};
use mw_items::fill_plan::FillSnapshot;
use mw_items::flow::FlowBook;
use mw_items::{BookmarkEntry, BookmarkStore, GroupMode, PlayerInv, Recipe, RecipeGroup};

use super::layout::{self, RailHit};
use super::{BookmarkRail, RailChainTrigger};
use crate::draw::{Align, DrawList, Rect};
use crate::input::Modifiers;
use crate::layout_3col::RailMode;
use crate::theme::{CYAN, TEXT, TEXT_DIM, TEXT_SIZE};
use crate::ui::{Data, Screen};
use crate::widgets::{button_state, ButtonState};

pub(crate) use super::craft_tip::{format_plan_tip, format_preflight_error};

/// 依据点击时的修饰键推导连锁合成模式：默认 1×、`Shift` 最大批、`Ctrl` 补齐缺口。
pub(crate) const fn mode_from_mods(mods: Modifiers) -> ChainModeKind {
    if mods.shift {
        ChainModeKind::MaxExecutable
    } else if mods.ctrl {
        ChainModeKind::CraftMissing
    } else {
        ChainModeKind::Once
    }
}

/// 依据当前打开屏幕推导合成工位等级（工作台与库网合成终端 3×3，其余随身 2×2）。
pub(crate) fn screen_tier(screen: &Screen) -> WorkstationTier {
    match screen {
        Screen::Inventory(s) if s.dim >= 3 => WorkstationTier::Workbench3x3,
        Screen::Vault(_) => WorkstationTier::Workbench3x3,
        _ => WorkstationTier::Hand2x2,
    }
}

/// 定位 `Shift+C` 热键在左收藏栏对应的连锁合成目标（悬停优先，其次选中/活动组）。
pub(crate) fn hotkey_target(
    rail: &BookmarkRail,
    mode: RailMode,
    store: &BookmarkStore,
    mods: Modifiers,
    touch: bool,
) -> Option<RailChainTrigger> {
    let cmode = if mods.ctrl {
        ChainModeKind::CraftMissing
    } else {
        ChainModeKind::Once
    };
    if let Some(lay) = rail.current_layout(mode, store, touch) {
        match layout::hit_test(&lay, rail.pointer) {
            Some(
                RailHit::EntryRow(gid, idx)
                | RailHit::EntryCraft(gid, idx)
                | RailHit::EntryCount(gid, idx),
            ) => {
                return Some(RailChainTrigger::Entry {
                    group_id: gid,
                    entry_idx: idx,
                    mode: cmode,
                });
            }
            Some(
                RailHit::GroupToggle(gid)
                | RailHit::GroupStrip(gid)
                | RailHit::GroupChainCraft(gid)
                | RailHit::GroupCount(gid),
            ) => {
                return Some(RailChainTrigger::Group {
                    group_id: gid,
                    mode: cmode,
                });
            }
            _ => {}
        }
    }
    if let Some((gid, idx)) = &rail.selected {
        if store.group(gid).and_then(|g| g.entries.get(*idx)).is_some() {
            return Some(RailChainTrigger::Entry {
                group_id: gid.clone(),
                entry_idx: *idx,
                mode: cmode,
            });
        }
    }
    let gid = rail
        .active_group_id(store)
        .or_else(|| {
            store
                .groups
                .iter()
                .find(|g| g.mode == GroupMode::ChainMode && !g.entries.is_empty())
                .map(|g| g.id.as_str())
        })?
        .to_owned();
    Some(RailChainTrigger::Group {
        group_id: gid,
        mode: cmode,
    })
}

/// 为整个配方组规划连锁合成计划（支持附加库网/邻近容器快照）。
pub(crate) fn plan_for_group_with(
    group: &RecipeGroup,
    store: &BookmarkStore,
    data: &Data,
    player: &PlayerInv,
    extra: &[mw_items::fill_plan::ContainerSnap],
    tier: WorkstationTier,
    mode: ChainModeKind,
) -> Result<CraftPlan, PreflightError> {
    let book = FlowBook::new(data.items, data.recipes, &[]);
    let snap = FillSnapshot::from_player(player, extra);
    plan_chain_group(
        &book,
        data.items,
        data.recipes,
        &snap,
        group,
        &store.preferred,
        tier,
        mode,
        true,
        &BomRules::default(),
    )
}

/// 为整个配方组规划连锁合成计划。
pub(crate) fn plan_for_group(
    group: &RecipeGroup,
    store: &BookmarkStore,
    data: &Data,
    player: &PlayerInv,
    tier: WorkstationTier,
    mode: ChainModeKind,
) -> Result<CraftPlan, PreflightError> {
    plan_for_group_with(group, store, data, player, &[], tier, mode)
}

/// 为单条收藏条目规划连锁合成计划（支持附加库网/邻近容器快照）。
#[allow(clippy::too_many_arguments)]
pub(crate) fn plan_for_entry_with(
    group: &RecipeGroup,
    entry: &BookmarkEntry,
    store: &BookmarkStore,
    data: &Data,
    player: &PlayerInv,
    extra: &[mw_items::fill_plan::ContainerSnap],
    tier: WorkstationTier,
    mode: ChainModeKind,
) -> Result<CraftPlan, PreflightError> {
    let book = FlowBook::new(data.items, data.recipes, &[]);
    let snap = FillSnapshot::from_player(player, extra);
    let mult = u64::from(group.batch_multiplier.max(1));
    let target = match entry {
        BookmarkEntry::PinnedItem {
            item_key,
            target_count,
        } => BomTarget::new(item_key.clone(), u64::from((*target_count).max(1)) * mult),
        BookmarkEntry::SavedRecipe {
            recipe_id,
            output_key,
            target_count,
            ..
        } => BomTarget::with_recipe(
            output_key.clone(),
            u64::from((*target_count).max(1)) * mult,
            recipe_id.clone(),
        ),
    };
    plan_chain_targets(
        &book,
        data.items,
        data.recipes,
        &snap,
        &[target],
        &store.preferred,
        tier,
        mode,
        true,
        &BomRules::default(),
    )
}

/// 为单条收藏条目规划连锁合成计划。
pub(crate) fn plan_for_entry(
    group: &RecipeGroup,
    entry: &BookmarkEntry,
    store: &BookmarkStore,
    data: &Data,
    player: &PlayerInv,
    tier: WorkstationTier,
    mode: ChainModeKind,
) -> Result<CraftPlan, PreflightError> {
    plan_for_entry_with(group, entry, store, data, player, &[], tier, mode)
}

/// 为单条配方卡片规划连锁合成计划（支持附加库网/邻近容器快照）。
pub(crate) fn plan_for_recipe_with(
    recipe: &Recipe,
    store: &BookmarkStore,
    data: &Data,
    player: &PlayerInv,
    extra: &[mw_items::fill_plan::ContainerSnap],
    tier: WorkstationTier,
    mode: ChainModeKind,
) -> Result<CraftPlan, PreflightError> {
    let book = FlowBook::new(data.items, data.recipes, &[]);
    let snap = FillSnapshot::from_player(player, extra);
    plan_chain_recipe(
        &book,
        data.items,
        data.recipes,
        &snap,
        recipe,
        &store.preferred,
        tier,
        mode,
        true,
        &BomRules::default(),
    )
}

/// 为单条配方卡片规划连锁合成计划。
pub(crate) fn plan_for_recipe(
    recipe: &Recipe,
    store: &BookmarkStore,
    data: &Data,
    player: &PlayerInv,
    tier: WorkstationTier,
    mode: ChainModeKind,
) -> Result<CraftPlan, PreflightError> {
    plan_for_recipe_with(recipe, store, data, player, &[], tier, mode)
}

/// 绘制紧凑连锁合成按钮（遵循当前 `Look` 与主题语义色）。
pub(crate) fn draw_chain_btn(out: &mut DrawList, r: Rect, hover: bool, ready: bool) {
    let st = ButtonState {
        hover,
        active: ready,
        ..ButtonState::default()
    };
    button_state(out, r, "", st);
    let fg = out.look.text(if ready {
        CYAN
    } else if hover {
        TEXT
    } else {
        TEXT_DIM
    });
    out.text(
        r.x + r.w * 0.5,
        r.y + (r.h - TEXT_SIZE + 1.0) * 0.5,
        "⛓",
        TEXT_SIZE - 2.0,
        fg,
        Align::Center,
    );
}
