//! 按存档清单里的额外维度记录建模拟实例，并用 `DimGate::mount` 挂载。

use super::dim_slot::{DimHandle, DimensionState};
use super::{AuthorityState, TerrainModule};
use crate::authority::chests::ChestHost;
use crate::authority::service::loader::Loader;
use crate::authority::wildlife::Wildlife;
use anyhow::{anyhow, Context, Result};
use mw_runtime::{ModuleSet, WorldConfig};
use mw_save::{DirStore, StateStore};
use mw_world::ChunkPos;
use mw_worldgen::dimension::{DimensionDef, DimensionId};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, RwLock};

/// 建实例用的、不随维度变化的材料。
pub(super) struct Host<'a> {
    pub positions: &'a BTreeSet<ChunkPos>,
    pub regional: bool,
    pub seed: i64,
    pub wildlife: crate::authority::WildlifeLimits,
    pub policy: mw_runtime::MissingPackPolicy,
    /// 这次开服建好的物品与配方表，和主维度用同一份。
    pub tables: &'a Arc<crate::authority::pack_wire::Tables>,
}

/// 空额外维度延迟开厂所需的共享材料。
pub(super) struct LazyFactory {
    plan: mw_runtime::PackPlan,
    seed: i64,
    tables: Arc<crate::authority::pack_wire::Tables>,
}

impl AuthorityState {
    /// 切到 `dim` 之后备好它的工厂线。主维度的开服时就在；而且从额外维度里执行时，
    /// 主维度的字段不在停放表里，不能再切进去。
    pub(in crate::authority) fn ensure_factory_in(&mut self, dim: &DimensionId) -> Result<()> {
        if dim.is_main() {
            return Ok(());
        }
        self.in_dim(dim, Self::ensure_factory)?
    }

    /// 若当前额外维度尚未装配工厂线，按延迟参数打开并挂回 `self.factory`。
    pub(in crate::authority) fn ensure_factory(&mut self) -> Result<()> {
        if self.factory.is_some() {
            return Ok(());
        }
        let Some(lazy) = self.factory_lazy.take() else {
            return Ok(());
        };
        let reg =
            crate::save_read::block_registry(self.catalog.block_names.iter().map(String::as_str))?;
        let mut store = DirStore::open_readonly(&self.storage.save_dir, &reg)?;
        let slug = self.route.cur_dim.file_slug();
        let opened = store.in_dimension(&slug, |s| {
            crate::authority::factory::FactoryHost::for_plan_ordered(
                &lazy.plan,
                &reg,
                (lazy.seed, self.world.now_ms()),
                &lazy.tables,
                s,
            )
        })?;
        self.factory = opened;
        Ok(())
    }
}

/// 给 `st` 装上清单里每个额外维度的实例。非区域模式没有按需加载，所以把授权名单里的区块
/// 一次装入；区域模式的区块随玩家兴趣按需载入。返回供服务层使用的发布缓存与区块来源。
pub(super) fn attach(
    st: &mut AuthorityState,
    defs: &[DimensionDef],
    store: &mut DirStore,
    meta: &mw_save::WorldMeta,
    host: Host<'_>,
) -> Result<BTreeMap<DimensionId, DimHandle>> {
    let regional = host.regional;
    let mut handles = BTreeMap::new();
    if regional {
        let main = Loader::from_meta(store.dir().to_path_buf(), meta, None, true)?;
        st.route.loaders.insert(DimensionId::main(), Arc::new(main));
    }
    for def in defs.iter().filter(|d| !d.id.is_main()) {
        let loader = Loader::from_meta(store.dir().to_path_buf(), meta, Some(def), regional)?;
        handles.insert(def.id.clone(), mount(st, def, store, loader, &host)?);
    }
    if regional {
        // 区域模式的区块按需载入，崩溃或重启后要先把有工厂的区块登记回来。
        st.resume_factory_chunks()?;
        for dim in st.extra_dims() {
            st.in_dim(&dim, AuthorityState::resume_factory_chunks)??;
        }
    }
    // 无论是否区域模式，开服时都同步加载票到有效模拟集合；区域模式同时重新挂载区块。
    st.resume_ticket_chunks()?;
    for dim in st.extra_dims() {
        st.in_dim(&dim, AuthorityState::resume_ticket_chunks)??;
    }
    Ok(handles)
}

/// 建好一个维度的实例并挂载，返回服务层要的发布缓存与区块来源。
pub(super) fn mount(
    st: &mut AuthorityState,
    def: &DimensionDef,
    store: &mut DirStore,
    loader: Loader,
    host: &Host<'_>,
) -> Result<DimHandle> {
    let slot = build_slot(st, def, store, host)?;
    let pubs = Arc::clone(&slot.publications);
    let loader = Arc::new(loader);
    if let Some(spawn) = def.spawn {
        st.route.dim_spawns.insert(def.id.clone(), spawn);
    }
    st.route.parked.insert(def.id.clone(), slot);
    st.route.loaders.insert(def.id.clone(), Arc::clone(&loader));
    if !host.regional {
        for &pos in host.positions {
            st.in_dim(&def.id, |st| st.ensure_resident(pos))??;
        }
    }
    st.route.dims.mount(def.id.clone());
    Ok(DimHandle { pubs, loader })
}

fn build_slot(
    st: &AuthorityState,
    def: &DimensionDef,
    store: &mut DirStore,
    host: &Host<'_>,
) -> Result<DimensionState> {
    let drop_field = crate::authority::drop_field::ServerDropField::with_table(Arc::clone(
        &st.catalog.block_table,
    ));
    let space_drops = crate::authority::drop_space::ServerSpaceDrops::default();
    space_drops.set_dim(def.id.as_str());
    let drop_sim_gate = mw_mod_drops::SimGate::new();
    let mut set = ModuleSet::new();
    set.add(TerrainModule::new(
        (*st.catalog.blocks).clone(),
        BTreeMap::new(),
    ));
    // 玩法包与主维度同一份装配计划：每个维度的世界里各有一份玩法域状态。
    let plan = st.world.pack_plan().cloned();
    if st.catalog.drops_enabled {
        crate::authority::pack_wire::add_drops_with_field(
            &mut set,
            plan.as_ref(),
            &st.catalog.blocks,
            None,
            Arc::new(drop_field.clone()),
            Arc::new(space_drops.clone()),
            drop_sim_gate.clone(),
        );
    }
    if let Some(plan) = &plan {
        set.with_pack_plan(plan.clone());
    }
    let mut world = set
        .build(WorldConfig {
            tick_ms: st.world.tick_ms(),
            ..Default::default()
        })
        .map_err(|e| anyhow!("dimension {} world build {e:?}", def.id.as_str()))?;
    let reg = crate::save_read::block_registry(st.catalog.block_names.iter().map(String::as_str))?;
    let slug = def.id.file_slug();
    let saved = store.in_dimension(&slug, |s| s.read_state("runtime-meta"))?;
    if saved.is_some() {
        store
            .in_dimension(&slug, |s| match &plan {
                Some(plan) => world.load_with_policy(s, plan, host.policy),
                None => world.load(s),
            })
            .map_err(|e| anyhow!("dimension {} world load {e:?}", def.id.as_str()))?;
    }
    // 生物、环境与物理也各维度一份：种子由世界种子与维度标识派生，区块随装入逐个登记。
    let wildlife = store.in_dimension(&slug, |s| {
        let kinds = plan
            .as_ref()
            .map(|p| crate::authority::pack_wire::content::actor_kinds(p, &st.packs.custom));
        let mut w = Wildlife::open_with(
            s,
            mw_worldgen::dimension::derive_seed(host.seed, &def.id),
            world.now_ms(),
            &BTreeSet::new(),
            host.wildlife,
            &kinds.unwrap_or_default(),
        )?;
        w.open_carts(s, st.chests.items())?;
        Ok::<_, anyhow::Error>(w)
    })?;
    let circuit = store.in_dimension(&slug, |s| {
        crate::authority::circuit::CircuitHost::open(s, &st.catalog.block_names)
    })?;
    let copper_golems = store.in_dimension(&slug, |s| {
        crate::authority::copper_golem::CopperGolemHost::open(s)
    })?;
    let decks = store.in_dimension(&slug, |s| {
        crate::authority::decks::Decks::open_in(s, &reg, def.id.as_str())
    })?;
    let load_tickets = store.in_dimension(&slug, |s| {
        // 仅主维度常驻出生区；额外维度保留已存盘的 `/forceload` 与内部票，区块按需或由传送门/加载器挂载。
        crate::authority::load_tickets::TicketHost::open(s, None, 0, [])
    })?;
    // 容器在该维度的命名空间里读写。
    let chests = store
        .in_dimension(&slug, |s| ChestHost::load(s, Arc::clone(st.chests.items())))?
        .with_sim(st.players.recipes.clone(), world.now_ms());
    // 工厂线在该维度的命名空间里读写，种子与生物同一派生；计划里没有机器包则没有。
    // 没有工厂存档记录且无旧区域文件的空维度延迟开厂，避免空占数十 MiB。
    let mut factory_lazy = None;
    let factory = match &plan {
        Some(plan) if plan.contains("machine") => {
            let dim_seed = mw_worldgen::dimension::derive_seed(host.seed, &def.id);
            let has_saved = store.in_dimension(&slug, |s| {
                crate::authority::factory::FactoryHost::has_saved(s, &slug)
            })?;
            if has_saved {
                store.in_dimension(&slug, |s| {
                    crate::authority::factory::FactoryHost::for_plan_ordered(
                        plan,
                        &reg,
                        (dim_seed, world.now_ms()),
                        host.tables,
                        s,
                    )
                })?
            } else {
                factory_lazy = Some(LazyFactory {
                    plan: plan.clone(),
                    seed: dim_seed,
                    tables: Arc::clone(host.tables),
                });
                None
            }
        }
        _ => None,
    };
    let (mut farm, mut husbandry, mut combat) = (None, None, None);
    if let Some(plan) = &plan {
        let seed = mw_worldgen::dimension::derive_seed(host.seed, &def.id);
        let (items, names, now) = (st.chests.items(), &st.catalog.block_names, world.now_ms());
        farm = store.in_dimension(&slug, |s| {
            crate::authority::farm::FarmServer::open(plan, s, items, names, seed, now)
        })?;
        husbandry = store.in_dimension(&slug, |s| {
            crate::authority::husbandry::HusbandryServer::open(plan, s, items, names, seed, now)
        })?;
        combat = store.in_dimension(&slug, |s| {
            crate::authority::combat::open_with_hulls(
                plan,
                s,
                (seed, now),
                &wildlife,
                (items, names),
                st.catalog.combat_hulls.clone(),
                Some(Arc::clone(&st.catalog.blocks)),
            )
        })?;
    }
    let field = st.dimension_gravity(def.id.as_str());
    let accel = mw_physics::GravityField::sample(&field, def.id.as_str(), [0.0; 3], 0).accel;
    let mut slot = DimensionState::new(
        world,
        Arc::new(RwLock::new(BTreeMap::new())),
        chests,
        wildlife,
        (circuit, decks, load_tickets),
        factory,
        (drop_field, space_drops),
    );
    slot.factory_lazy = factory_lazy;
    slot.copper_golems = copper_golems;
    (slot.farm, slot.husbandry, slot.combat) = (farm, husbandry, combat);
    slot.wildlife.set_gravity(accel);
    slot.decks.set_dim_gravity(field);
    slot.space_drops.set_dim_gravity(accel);
    slot.drop_sim_gate = drop_sim_gate;
    Ok(slot)
}

/// 第一次用到时打开区块载入器。
pub(super) fn loader<'a>(
    slot: &'a mut Option<Loader>,
    dir: &std::path::Path,
) -> Result<&'a Loader> {
    if slot.is_none() {
        *slot = Some(Loader::open(dir.to_path_buf())?);
    }
    slot.as_ref().context("missing chunk loader")
}
