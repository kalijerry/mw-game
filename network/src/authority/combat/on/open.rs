//! 战斗宿主的装配与跨维度只读外形表预建。

use super::{ground, sites, CombatServer, COMBAT_PACK};
use crate::authority::block_table::WalkDefs;
use crate::authority::wildlife::Wildlife;
use anyhow::{anyhow, Result};
use mw_items::ItemRegistry;
use mw_mod_combat::host::{
    ActorInfo, ActorLookup, Calm, CombatHost, BONE_ITEM, COMBAT_STATE_DOMAIN, HOUND_MIN_STAGE,
    IRON_SWORD, MOB_KINDS, WOODEN_SWORD,
};
use mw_runtime::{PackPlan, StateStore};
use mw_sandbox::opening::{CALM_ARCHER_PERCENT, CALM_MS};
use mw_world::environment::WeatherRegistry;
use mw_world::NameTable;
use std::collections::{BTreeSet, VecDeque};
use std::sync::Arc;

/// 生物台账读数，导入旧布局用。
struct Book<'a>(&'a Wildlife);

impl ActorLookup for Book<'_> {
    fn actor(&self, id: u64) -> Option<ActorInfo> {
        let rec = self.0.actor_record(id)?;
        Some(ActorInfo {
            is_mob: MOB_KINDS.iter().any(|k| self.0.is_kind(id, k)),
            pos_mm: rec.pose.pos_mm,
        })
    }
}

/// 若战斗包即将启用，预建供各维度共享的只读整机外形表。
pub(in crate::authority) fn prepare_hulls(
    plan: &PackPlan,
    items: &ItemRegistry,
    block_names: &[String],
) -> Result<Option<Arc<WalkDefs>>> {
    let ready = plan.contains(COMBAT_PACK)
        && [BONE_ITEM, WOODEN_SWORD, IRON_SWORD]
            .iter()
            .all(|k| items.id(k).is_some());
    ready
        .then(|| WalkDefs::hulls(block_names).map(Arc::new))
        .transpose()
}

/// 装配战斗宿主，复用跨维度共享的只读整机外形表与方块名表（未提供时原地构建）。
/// 计划里没有战斗、或物品表缺战斗物品时不接线，`combat_state` 域原样保留。
/// 读不出的壳层拒绝开服；当前布局内部读不出则从空起步并记日志，与单机一致。
pub(in crate::authority) fn open_with_hulls(
    plan: &PackPlan,
    store: &mut dyn StateStore,
    (seed, now): (i64, u64),
    wildlife: &Wildlife,
    (items, block_names): (&ItemRegistry, &[String]),
    shared_hulls: Option<Arc<WalkDefs>>,
    shared_names: Option<Arc<NameTable>>,
) -> Result<Option<CombatServer>> {
    if !plan.contains(COMBAT_PACK) {
        return Ok(None);
    }
    if [BONE_ITEM, WOODEN_SWORD, IRON_SWORD]
        .iter()
        .any(|key| items.id(key).is_none())
    {
        eprintln!("mw-network: 物品表缺少战斗物品，战斗玩法包本次不接线");
        return Ok(None);
    }
    let bytes = store.read_state(COMBAT_STATE_DOMAIN)?;
    let (host, note) = CombatHost::open(seed as u64, now, bytes.as_deref(), &Book(wildlife))
        .map_err(|e| anyhow!("{COMBAT_STATE_DOMAIN}: {e}"))?;
    if let Some(note) = note {
        eprintln!("{note}, starting empty");
    }
    let mut host = host;
    // 服务端还没有进度系统给阶段，工作犬从一开始就会出现（与单机一致）。
    host.set_stage(HOUND_MIN_STAGE);
    host.set_calm(Calm {
        until_ms: CALM_MS,
        archer_percent: CALM_ARCHER_PERCENT,
    });
    Ok(Some(CombatServer {
        owners: super::hound::load(store)?,
        told: Vec::new(),
        host,
        trail: Default::default(),
        last_ms: now,
        hits: VecDeque::new(),
        flags: ground::flag_table(block_names)?,
        hulls: match shared_hulls {
            Some(hulls) => hulls,
            None => Arc::new(WalkDefs::hulls(block_names)?),
        },
        weather: WeatherRegistry::new(),
        passive: BTreeSet::new(),
        sites: sites::SiteScan::with_names(
            shared_names.unwrap_or_else(|| Arc::new(NameTable::from_names(block_names.to_vec()))),
        ),
    }))
}
