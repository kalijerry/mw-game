//! `"frontier"` 预设下的高塔/地牢宝箱战利品查询与可选扩展方块查表辅助（独立服务端入口）。

use mw_coord::Coord;
use mw_mod_containers::{commit, Containers, ContainersDomain, ContainersStage, Plan, CHEST_SLOTS};
use mw_runtime::action::{Domain, ResKey};
use mw_world::{BlockDef, BlockId, BlockRegistry, Registry};
use std::collections::{BTreeMap, BTreeSet};

/// 战利品箱坐标散列盐值（与 `mw_sites` 各层盐值区分）。
const CHEST_POS_SALT: u32 = 0x464C_4348;

/// `"frontier"` 预设下四类结构宝箱的战利品来源描述符。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub(in crate::authority) enum FrontierChestKind {
    /// 小屋与微型前哨宝箱（`chest_tag` 见 `mw_sites::CHEST_*`）。
    Hut { chest_tag: u16 },
    /// Tier 1B 高塔宝箱。
    Tower { chest_tag: u16 },
    /// Tier 2 地牢宝箱。
    Dungeon { archetype: u16, room_tag: u16 },
    /// Tier 0 奇观宝箱。
    Wonder { archetype: u16, room_tag: u16 },
}

/// 战利品箱首次填充的执行结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub(in crate::authority) enum LootFillOutcome {
    /// 首次填充成功，返回写入的战利品条目数。
    Filled(usize),
    /// 该坐标已记录为填充完成，本次跳过（幂等）。
    AlreadyFilled,
    /// 容器内已有物品，标记为已填充且不覆盖原有内容。
    AlreadyOccupied,
    /// 非 `"frontier"` 预设或战利品表为空，仅标记已处理。
    EmptyLoot,
}

/// 记录已完成首次战利品填充的宝箱坐标，确保同一箱子重复打开不会二次刷物。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[allow(dead_code)]
pub(in crate::authority) struct LootChestLedger {
    filled: BTreeSet<[Coord; 3]>,
}

#[allow(dead_code)]
impl LootChestLedger {
    /// 判断该宝箱坐标是否已完成首次填充。
    pub(in crate::authority) fn is_filled(&self, pos: [Coord; 3]) -> bool {
        self.filled.contains(&pos)
    }

    /// 若 `pos` 尚未标记则返回 `true` 并写入标记；已标记则返回 `false`。
    pub(in crate::authority) fn mark_filled(&mut self, pos: [Coord; 3]) -> bool {
        self.filled.insert(pos)
    }

    /// 已标记的宝箱数量。
    pub(in crate::authority) fn len(&self) -> usize {
        self.filled.len()
    }

    /// 是否尚无任何已标记宝箱。
    pub(in crate::authority) fn is_empty(&self) -> bool {
        self.filled.is_empty()
    }
}

/// 由世界种子与 64 位 [`Coord`] 宝箱坐标确定性派生 `site_id`。
#[allow(dead_code)]
pub(in crate::authority) fn chest_site_id(seed: i64, pos: [Coord; 3]) -> u64 {
    mw_worldgen::hash::hash3_versioned(
        mw_sites::SITE_VERSION,
        seed,
        CHEST_POS_SALT,
        pos[0],
        pos[1],
        pos[2],
    )
}

/// 按结构宝箱类型查询 `"frontier"` 预设下的确定性战利品列表；非 `"frontier"` 返回空列表。
#[allow(dead_code)]
pub(in crate::authority) fn resolve_frontier_loot(
    preset: &str,
    seed: i64,
    site_id: u64,
    kind: FrontierChestKind,
    ext: &mw_sites::SitePackExt,
) -> Vec<mw_sites::LootEntry> {
    match kind {
        FrontierChestKind::Hut { chest_tag } => {
            crate::authority::service::loader::frontier_hut_loot(preset, seed, site_id, chest_tag)
        }
        FrontierChestKind::Tower { chest_tag } => {
            frontier_tower_loot(preset, seed, site_id, chest_tag)
        }
        FrontierChestKind::Dungeon {
            archetype,
            room_tag,
        } => frontier_dungeon_loot(preset, seed, site_id, archetype, room_tag),
        FrontierChestKind::Wonder {
            archetype,
            room_tag,
        } => frontier_wonder_loot(preset, seed, site_id, archetype, room_tag, ext),
    }
}

/// 幂等、确定性地对结构战利品箱执行首次填充。
///
/// - 已在 `ledger` 标记过的坐标直接返回 [`LootFillOutcome::AlreadyFilled`]。
/// - 若目标容器已存在且任意槽位非空，则仅标记 `ledger` 而不覆盖已有物品，返回
///   [`LootFillOutcome::AlreadyOccupied`]。
/// - 否则依据世界种子与 64 位 [`Coord`] 坐标哈希派生 `site_id`，调用对应战利品表并提交。
#[allow(dead_code, clippy::too_many_arguments)]
pub(in crate::authority) fn try_fill_loot_chest(
    preset: &str,
    seed: i64,
    pos: [Coord; 3],
    kind: FrontierChestKind,
    ext: &mw_sites::SitePackExt,
    ledger: &mut LootChestLedger,
    containers: &mut Containers,
    now_ms: u64,
) -> Result<LootFillOutcome, String> {
    if ledger.is_filled(pos) {
        return Ok(LootFillOutcome::AlreadyFilled);
    }
    if containers
        .get(pos)
        .is_some_and(|chest| chest.slots().iter().any(Option::is_some))
    {
        ledger.mark_filled(pos);
        return Ok(LootFillOutcome::AlreadyOccupied);
    }
    let site_id = chest_site_id(seed, pos);
    let loot = resolve_frontier_loot(preset, seed, site_id, kind, ext);
    if loot.is_empty() {
        ledger.mark_filled(pos);
        return Ok(LootFillOutcome::EmptyLoot);
    }
    let mut stage = ContainersStage::default();
    if containers.get(pos).is_none() {
        let create = Plan::Create {
            pos,
            slots: CHEST_SLOTS as u32,
            furnace: false,
        };
        ContainersDomain::apply(containers, &mut stage, &create)
            .map_err(|r| format!("frontier loot create rejected: {r:?}"))?;
    }
    let put = Plan::Put {
        pos,
        stacks: loot
            .iter()
            .map(|entry| (ResKey::plain(entry.item.to_owned()), u32::from(entry.count)))
            .collect(),
    };
    ContainersDomain::apply(containers, &mut stage, &put)
        .map_err(|r| format!("frontier loot put rejected: {r:?}"))?;
    commit(containers, stage, now_ms);
    ledger.mark_filled(pos);
    Ok(LootFillOutcome::Filled(loot.len()))
}

/// 仅在 `"frontier"` 预设下查询 Tier 1B 高塔宝箱的确定性战利品；默认预设返回空列表。
#[allow(dead_code)]
pub(in crate::authority) fn frontier_tower_loot(
    preset: &str,
    seed: i64,
    site_id: u64,
    chest_tag: u16,
) -> Vec<mw_sites::LootEntry> {
    if preset == mw_sites::FRONTIER_PRESET {
        mw_sites::tower_chest_loot(seed, mw_sites::SITE_VERSION, site_id, chest_tag)
    } else {
        Vec::new()
    }
}

/// 仅在 `"frontier"` 预设下查询 Tier 2 地牢宝箱的确定性战利品；默认预设返回空列表。
#[allow(dead_code)]
pub(in crate::authority) fn frontier_dungeon_loot(
    preset: &str,
    seed: i64,
    site_id: u64,
    archetype: u16,
    room_tag: u16,
) -> Vec<mw_sites::LootEntry> {
    if preset == mw_sites::FRONTIER_PRESET {
        mw_sites::dungeon_chest_loot(seed, mw_sites::SITE_VERSION, site_id, archetype, room_tag)
    } else {
        Vec::new()
    }
}

/// 仅在 `"frontier"` 预设下查询 Tier 0 奇观宝箱的确定性战利品（挂载空或注入 `SitePackExt`）。
#[allow(dead_code)]
pub(in crate::authority) fn frontier_wonder_loot(
    preset: &str,
    seed: i64,
    site_id: u64,
    archetype: u16,
    room_tag: u16,
    ext: &mw_sites::SitePackExt,
) -> Vec<mw_sites::LootEntry> {
    if preset == mw_sites::FRONTIER_PRESET {
        mw_sites::wonder_chest_loot_with_ext(
            seed,
            mw_sites::SITE_VERSION,
            site_id,
            archetype,
            room_tag,
            ext,
        )
    } else {
        Vec::new()
    }
}

/// 为生成器注册 `mw-sites` 必需及宿主已存在的全部可选扩展方块，返回按名索引的编号表。
pub(in crate::authority) fn collect_site_ids(
    original: &mut Registry,
    registry: &Registry,
) -> Result<BTreeMap<&'static str, BlockId>, String> {
    let mut ids = BTreeMap::new();
    for &name in mw_sites::EXTRA_BLOCKS
        .iter()
        .chain(mw_sites::DUNGEON_EXTRA_BLOCKS.iter())
        .chain(mw_sites::WONDER_EXTRA_BLOCKS.iter())
        .chain(mw_sites::OPTIONAL_BLOCKS.iter())
    {
        if original.lookup(name).is_none() && registry.lookup(name).is_some() {
            original.register(BlockDef::solid(name, 1))?;
        }
        if let Some(id) = original.lookup(name) {
            ids.insert(name, id);
        }
    }
    Ok(ids)
}

/// 玩家首次打开标记为 `"frontier"` 战利品箱坐标时调用：确定性填充物品并标脏以便落盘；
/// 重复打开或容器已有物品时幂等跳过，不刷物不覆盖。
pub(in crate::authority) fn maybe_fill_on_open(
    st: &mut super::state::AuthorityState,
    pos: [Coord; 3],
    kind: FrontierChestKind,
) -> Result<LootFillOutcome, String> {
    let seed = st.server.world_info.0;
    let preset = st.server.world_info.2.clone();
    let now_ms = st.world.now_ms();
    let ext = mw_sites::SitePackExt::default();
    let chests = &mut st.dim.chests;
    let outcome = try_fill_loot_chest(
        &preset,
        seed,
        pos,
        kind,
        &ext,
        &mut chests.loot_ledger,
        &mut chests.containers,
        now_ms,
    )?;
    if matches!(outcome, LootFillOutcome::Filled(_)) {
        chests.mark_external();
    }
    Ok(outcome)
}

/// 若 `pos` 已登记为待填充的 `"frontier"` 战利品箱，则执行首次填充并移除待办标记。
pub(in crate::authority) fn maybe_fill_registered_on_open(
    st: &mut super::state::AuthorityState,
    pos: [Coord; 3],
) -> Result<Option<LootFillOutcome>, String> {
    let Some(kind) = st.chests.loot_chests.get(&pos).copied() else {
        return Ok(None);
    };
    let outcome = maybe_fill_on_open(st, pos, kind)?;
    st.chests.loot_chests.remove(&pos);
    Ok(Some(outcome))
}

#[cfg(test)]
mod open_tests;
#[cfg(test)]
mod tests;
