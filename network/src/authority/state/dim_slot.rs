//! 额外维度的模拟实例：每个维度有自己的 `World`、驻留区块、发布缓存与脏集，
//! 玩家、会话账本、背包、授权与交接日志仍由宿主共用。
//!
//! 模拟线程一次只处理一个维度，所以用整块 [`DimensionState`] 换入换出：
//! [`AuthorityState::in_dim`] 把目标维度的 [`DimensionState`] 与当前 `self.dim` 执行单次
//! `std::mem::swap`，消除逐字段手写交换，避免新增维度独有字段时漏换。

use super::AuthorityState;
use crate::sync::{Entity, Publication};
use anyhow::{anyhow, Result};
use mw_coord::Coord;
use mw_runtime::World;
use mw_world::ChunkPos;
use mw_worldgen::dimension::DimensionId;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, RwLock};

/// 发布缓存：区块位置到已编码场景。
pub(crate) type Pubs = Arc<RwLock<BTreeMap<ChunkPos, Arc<Publication>>>>;

/// 单个维度独有的全部模拟状态（主维度平时驻留于 `AuthorityState::dim`，额外维度停放于 `parked`）。
pub(in crate::authority) struct DimensionState {
    pub(in crate::authority) world: World,
    pub(in crate::authority) resident: BTreeSet<ChunkPos>,
    pub(super) evictable: super::evict::Evictable,
    pub(super) residency: super::residency::ResidencyCache,
    pub(super) last_in_window: BTreeMap<ChunkPos, u64>,
    pub(super) force_loaded: BTreeSet<ChunkPos>,
    pub(in crate::authority) dirty_chunks: BTreeSet<ChunkPos>,
    pub(in crate::authority) load_tickets: crate::authority::load_tickets::TicketHost,
    pub(super) publish_dirty: BTreeSet<ChunkPos>,
    pub(in crate::authority) published_drops: BTreeMap<ChunkPos, BTreeMap<u64, Entity>>,
    pub(in crate::authority) published_sleeping: BTreeMap<ChunkPos, BTreeMap<u64, bool>>,
    pub(in crate::authority) published_beams: super::beams::Beams,
    pub(in crate::authority) chunk_revs: BTreeMap<[Coord; 3], u64>,
    pub(in crate::authority) last_terrain_rev: u64,
    pub(in crate::authority) last_drops_rev: u64,
    pub(super) encoded_chunks: u64,
    pub(super) publications: Pubs,
    /// 该维度的容器状态：箱子按坐标属于所在维度，维度之间互不串用。
    pub(in crate::authority) chests: crate::authority::chests::ChestHost,
    /// 该维度的生物、环境与物理。
    pub(in crate::authority) wildlife: crate::authority::wildlife::Wildlife,
    /// 该维度的信号电路。
    pub(in crate::authority) circuit: crate::authority::circuit::CircuitHost,
    /// 该维度的铜箱氧化、铜傀儡与雕像姿势。
    pub(in crate::authority) copper_golems: crate::authority::copper_golem::CopperGolemHost,
    /// 该维度的附着空间。
    pub(in crate::authority) decks: crate::authority::decks::Decks,
    /// 该维度的普通世界掉落碰撞场。
    pub(in crate::authority) drop_field: crate::authority::drop_field::ServerDropField,
    /// 该维度的附着空间掉落解析器。
    pub(in crate::authority) space_drops: crate::authority::drop_space::ServerSpaceDrops,
    /// 该维度的掉落物模拟距离门控。
    pub(in crate::authority) drop_sim_gate: mw_mod_drops::SimGate,
    /// 该维度的轻量掉落物同步增量追踪器（随 `in_dim` 切换防多维串状态）。
    pub(in crate::authority) drop_feed: crate::authority::drops_query::DropFeedTracker,
    /// 该维度叠加的外部强制加载区块集合（加载票区块与手动叠加项并集）。
    pub(in crate::authority) forced_sim_chunks: super::sim_range::ForcedSim,
    pub(in crate::authority) sim_cache: super::sim_range::SimCache,
    /// 该维度的工厂线：机器按坐标属于所在维度，各维度有自己的工厂状态与域修订。
    pub(in crate::authority) factory: Option<crate::authority::factory::FactoryHost>,
    /// 该维度的农田与畜栏：按坐标记录，维度之间互不串用。
    pub(in crate::authority) farm: Option<crate::authority::farm::FarmServer>,
    pub(in crate::authority) husbandry: Option<crate::authority::husbandry::HusbandryServer>,
    /// 该维度的敌怪与工作犬：刷怪、命中各维度分开。
    pub(in crate::authority) combat: Option<crate::authority::combat::CombatServer>,
    /// 该维度的跃迁珍珠飞行与静滞舱状态。
    pub(in crate::authority) warp_pearls: super::warp_pearl::WarpPearlHost,
    /// 空维度延迟装配工厂线的参数，首次挂载区块或重放日志时才真正开厂。
    pub(super) factory_lazy: Option<super::dim_build::LazyFactory>,
}

impl DimensionState {
    pub(super) fn new(
        world: World,
        publications: Pubs,
        chests: crate::authority::chests::ChestHost,
        wildlife: crate::authority::wildlife::Wildlife,
        (circuit, decks, load_tickets): (
            crate::authority::circuit::CircuitHost,
            crate::authority::decks::Decks,
            crate::authority::load_tickets::TicketHost,
        ),
        factory: Option<crate::authority::factory::FactoryHost>,
        (drop_field, space_drops): (
            crate::authority::drop_field::ServerDropField,
            crate::authority::drop_space::ServerSpaceDrops,
        ),
    ) -> Self {
        let mut forced_sim_chunks = super::sim_range::ForcedSim::default();
        forced_sim_chunks.sync(load_tickets.forced_chunks());
        Self {
            last_terrain_rev: world.revision(super::TERRAIN_ID).unwrap_or(0),
            last_drops_rev: world.revision(super::DROPS_ID).unwrap_or(0),
            world,
            resident: BTreeSet::new(),
            evictable: Default::default(),
            residency: Default::default(),
            last_in_window: BTreeMap::new(),
            force_loaded: BTreeSet::new(),
            dirty_chunks: BTreeSet::new(),
            load_tickets,
            publish_dirty: BTreeSet::new(),
            published_drops: BTreeMap::new(),
            published_sleeping: BTreeMap::new(),
            published_beams: BTreeMap::new(),
            chunk_revs: BTreeMap::new(),
            encoded_chunks: 0,
            publications,
            chests,
            wildlife,
            circuit,
            copper_golems: crate::authority::copper_golem::CopperGolemHost {
                next_id: 1,
                ..Default::default()
            },
            decks,
            drop_field,
            space_drops,
            drop_sim_gate: mw_mod_drops::SimGate::new(),
            drop_feed: crate::authority::drops_query::DropFeedTracker::default(),
            forced_sim_chunks,
            sim_cache: Default::default(),
            factory,
            factory_lazy: None,
            farm: None,
            husbandry: None,
            combat: None,
            warp_pearls: Default::default(),
        }
    }
}

impl std::ops::Deref for AuthorityState {
    type Target = DimensionState;
    fn deref(&self) -> &Self::Target {
        &self.dim
    }
}

impl std::ops::DerefMut for AuthorityState {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.dim
    }
}

impl AuthorityState {
    /// 容器差量对应的日志部分；额外维度的域名带 `@维度标识`。
    pub(in crate::authority) fn chest_part(
        &self,
        stage: &mw_mod_containers::ContainersStage,
    ) -> Option<crate::authority::handoff_hook::Part> {
        self.dim.chests.part(stage).map(|mut part| {
            part.name = qualify(&part.name, &self.route.cur_dim);
            part
        })
    }

    /// 工厂差量对应的日志部分；额外维度的域名带 `@维度标识`。
    pub(in crate::authority) fn factory_part(
        &self,
        stage: &mw_mod_factory::FactoryStage,
    ) -> Option<crate::authority::handoff_hook::Part> {
        self.dim.factory.as_ref()?.part(stage).map(|mut part| {
            part.name = qualify(&part.name, &self.route.cur_dim);
            part
        })
    }

    /// 当前维度的出生点（脚下方块坐标）：主维度取世界元数据，额外维度取维度定义，可能没有。
    pub(in crate::authority) fn spawn_point(&self) -> Option<[i64; 3]> {
        if self.route.cur_dim.is_main() {
            self.server.spawn
        } else {
            self.route.dim_spawns.get(&self.route.cur_dim).copied()
        }
    }

    /// 已建成实例的额外维度，升序。
    pub(in crate::authority) fn extra_dims(&self) -> Vec<DimensionId> {
        self.route.parked.keys().cloned().collect()
    }

    /// 各维度的战斗宿主：当前换入的这一份和停放着的。
    #[cfg(feature = "combat")]
    pub(in crate::authority) fn combats_mut(
        &mut self,
    ) -> impl Iterator<Item = &mut crate::authority::combat::CombatServer> {
        let parked = self.route.parked.values_mut().map(|slot| &mut slot.combat);
        std::iter::once(&mut self.dim.combat)
            .chain(parked)
            .filter_map(Option::as_mut)
    }

    /// 各维度的野生生物宿主：当前换入的这一份和停放着的。
    pub(in crate::authority) fn wildlifes_mut(
        &mut self,
    ) -> impl Iterator<Item = &mut crate::authority::wildlife::Wildlife> {
        let parked = self
            .route
            .parked
            .values_mut()
            .map(|slot| &mut slot.wildlife);
        std::iter::once(&mut self.dim.wildlife).chain(parked)
    }

    /// 在维度 `dim` 的模拟实例上运行 `f`。该维度没有实例时返回错误，`f` 不运行。
    pub(in crate::authority) fn in_dim<R>(
        &mut self,
        dim: &DimensionId,
        f: impl FnOnce(&mut Self) -> R,
    ) -> Result<R> {
        if *dim == self.route.cur_dim {
            return Ok(f(self));
        }
        // 没有实例的维度对请求方就是被拒绝，与门禁里“未挂载”的表现一致。
        let mut slot = self
            .route
            .parked
            .remove(dim)
            .ok_or(crate::RequestError::Rejected)?;
        std::mem::swap(&mut self.dim, &mut slot);
        let prev = std::mem::replace(&mut self.route.cur_dim, dim.clone());
        let out = f(self);
        self.route.cur_dim = prev;
        std::mem::swap(&mut self.dim, &mut slot);
        // 换回后 `slot` 里是 `dim` 自己的字段，按它的标识重新停放。
        self.route.parked.insert(dim.clone(), slot);
        Ok(out)
    }

    // 离场事件可能在主维度处理，也可能在切换维度时处理。每个维度只查此玩家的许可。
    pub(in crate::authority) fn close_frequency_windows(&mut self, player: u64) {
        if let Some(host) = &mut self.dim.factory {
            host.close_frequency_window(player);
        }
        for slot in self.route.parked.values_mut() {
            if let Some(host) = &mut slot.factory {
                host.close_frequency_window(player);
            }
        }
    }

    pub(in crate::authority) fn mark_chunk_dirty(&mut self, pos: ChunkPos) {
        // 正常地形写入和日志重做共用此处。先撤已拆除的入口，再允许同刻的下一次访问。
        if let Some(host) = &mut self.dim.factory {
            host.reconcile_frequency_chunk(&self.dim.world, pos);
        }
        crate::authority::hand_use::casting::forget_broken(self, pos);
        self.dim.dirty_chunks.insert(pos);
        self.dim.publish_dirty.insert(pos);
        let rev = self
            .dim
            .chunk_revs
            .entry([pos.x, pos.y, pos.z])
            .or_insert(0);
        *rev = rev.saturating_add(1);
    }
}

/// 日志里世界域的名字：主维度保持原名，额外维度加 `@维度标识`。标识字符集不含 `@`。
pub(in crate::authority) fn qualify(domain: &str, dim: &DimensionId) -> String {
    if dim.is_main() {
        domain.to_owned()
    } else {
        format!("{domain}@{}", dim.as_str())
    }
}

/// [`qualify`] 的逆：拆出域名与维度。维度标识无效时报错。
pub(in crate::authority) fn split_qualified(name: &str) -> Result<(&str, DimensionId)> {
    match name.split_once('@') {
        None => Ok((name, DimensionId::main())),
        Some((domain, dim)) => Ok((domain, DimensionId::parse(dim).map_err(|e| anyhow!(e))?)),
    }
}

/// 额外维度对服务端宿主之外的可见部分：发布缓存与区块来源。
pub(crate) struct DimHandle {
    pub(crate) pubs: Pubs,
    pub(in crate::authority) loader: Arc<crate::authority::service::loader::Loader>,
}

/// 开服结果：状态、线程预算、玩法包信息与各额外维度的对外句柄。
pub(in crate::authority) type Built = (
    AuthorityState,
    mw_runtime::ThreadBudget,
    crate::authority::packs::PackInfo,
    BTreeMap<DimensionId, DimHandle>,
);
