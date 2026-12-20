//! 开服时选装玩法包对物品表与生物台账的接线：先挑物品表，再在登记了敌怪种类的生物台账上装配战斗宿主。

use super::Wildlife;
use crate::authority::wildlife::WildlifeLimits;
use anyhow::Result;
use mw_items::ItemRegistry;
use mw_runtime::{PackPlan, StateStore};
use mw_world::ChunkPos;
use std::collections::BTreeSet;
use std::sync::Arc;

/// 玩家背包用的物品表：战斗优先（它会带上农耕物品），其次农耕，最后是纯底座。
pub(super) fn items(
    plan: &PackPlan,
    given: &Option<Arc<ItemRegistry>>,
) -> Result<Arc<ItemRegistry>> {
    match crate::authority::combat::items(plan, given)? {
        Some(items) => Ok(items),
        None => crate::authority::farm::items(plan, given.clone()),
    }
}

/// 生物台账与战斗宿主。战斗要先登记敌怪种类才能装生物台账，装好后宿主才能按台账导入旧存档。
pub(super) fn wildlife(
    plan: &PackPlan,
    store: &mut dyn StateStore,
    (seed, now): (i64, u64),
    (positions, limits): (&BTreeSet<ChunkPos>, WildlifeLimits),
    reads: (&ItemRegistry, &[String]),
) -> Result<(Wildlife, Option<crate::authority::combat::CombatServer>)> {
    let kinds = crate::authority::combat::kinds(plan);
    let wildlife = Wildlife::open_with(store, seed, now, positions, limits, &kinds)?;
    let combat = crate::authority::combat::open(plan, store, (seed, now), &wildlife, reads)?;
    Ok((wildlife, combat))
}
