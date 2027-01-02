//! 开服装配收尾：挂载额外维度、重放交接日志、刷新发布缓存并启用重力下落刚体。

use super::{dim_build, dim_new, refresh_publications, AuthorityState, DimHandle};
use crate::authority::pool::prepare_world;
use crate::authority::service::AuthorityConfig;
use anyhow::{anyhow, bail, Context, Result};
use mw_runtime::{ModuleSet, PackPlan, ThreadBudget, World, WorldConfig};
use mw_save::WorldMeta;
use mw_world::{Chunk, ChunkPos};
use std::collections::{BTreeMap, BTreeSet};

/// 装配主维度 `World`：挂载门网络（世界级单份）、写入世界种子并保留线程预算。
pub(super) fn build_world(
    mut set: ModuleSet,
    plan: &PackPlan,
    meta: &WorldMeta,
    cfg: &AuthorityConfig,
) -> Result<(World, ThreadBudget)> {
    crate::authority::pack_wire::gates::attach(&mut set, plan);
    crate::authority::pack_wire::naval::attach(&mut set, plan);
    set.with_pack_plan(plan.clone());
    let (budget, world_threads) = prepare_world(&mut set, meta, cfg.thread_mode)?;
    let world = set
        .build(WorldConfig {
            tick_ms: cfg.tick_ms,
            threads: world_threads,
            seed: meta.seed as u64,
        })
        .map_err(|e| anyhow!("authority world build {e:?}"))?;
    Ok((world, budget))
}

/// 装配主维度功能矿车与电路/甲板/主线宿主，保持 `build.rs` 精简。
pub(super) fn open_main_wildlife_carts(
    store: &mut mw_save::DirStore,
    wildlife: &mut crate::authority::wildlife::Wildlife,
    items: &std::sync::Arc<mw_items::ItemRegistry>,
    (block_names, blocks): (&[String], &mw_world::Registry),
    (seed, spawn, spawn_radius): (i64, Option<[i64; 3]>, u8),
    fallback_spawn: impl IntoIterator<Item = ChunkPos>,
) -> Result<(
    crate::authority::circuit::CircuitHost,
    crate::authority::decks::Decks,
    crate::authority::mainline::MainlineHost,
    crate::authority::load_tickets::TicketHost,
)> {
    wildlife.open_carts(store, items)?;
    let circuit = crate::authority::circuit::CircuitHost::open(store, block_names)?;
    let main = mw_worldgen::dimension::DimensionId::main();
    let decks = crate::authority::decks::Decks::open_in(store, blocks, main.as_str())?;
    let mainline = crate::authority::mainline::MainlineHost::open(store, seed)?;
    let tickets = crate::authority::load_tickets::TicketHost::open(
        store,
        spawn,
        spawn_radius,
        fallback_spawn,
    )?;
    Ok((circuit, decks, mainline, tickets))
}

pub(super) fn attach_and_recover(
    state: &mut AuthorityState,
    dimensions: &[mw_worldgen::dimension::DimensionDef],
    store: &mut mw_save::DirStore,
    meta: &WorldMeta,
    host: dim_build::Host<'_>,
    (applied_upto, replay_before): (u64, u64),
) -> Result<BTreeMap<mw_worldgen::dimension::DimensionId, DimHandle>> {
    state.story.quest.build(store.dir());
    state.route.maker = Some(dim_new::Maker::new(store.dir(), &host));
    let handles = dim_build::attach(state, dimensions, store, meta, host)?;
    // 先重放交接日志，再开放入场。
    let replay_start = std::time::Instant::now();
    let replayed =
        crate::authority::handoff_replay::recover_before(state, applied_upto, replay_before)
            .map_err(|e| e.context(crate::authority::handoff::JournalUnusable))?;
    let replay_us = replay_start.elapsed().as_micros() as u64;
    if let Some(log) = &mut state.storage.handoff {
        let ops = replayed.redone + replayed.skipped + replayed.sealed;
        log.record_startup_replay(replay_us, ops);
    }
    if replayed != Default::default() {
        // 重放改了世界与掉落，已构建的发布缓存要跟上，才不会向客户端提供崩溃前的场景。
        refresh_publications(state)?;
        for dim in state.extra_dims() {
            state.in_dim(&dim, refresh_publications)??;
        }
        eprintln!("mw-network: journal replay {replayed:?}");
    }
    state.enable_loose_bodies()?;
    let gamerules = state.server.srv_world.gamerules;
    state.wildlife.apply_gamerules(&gamerules)?;
    state.set_random_tick_speed(gamerules.random_tick_speed);
    super::bonus_chest::ensure_bonus_chest(state)?;
    crate::authority::pack_wire::naval::ensure_starter_chest(state)?;
    for dim in state.extra_dims() {
        state.in_dim(&dim, AuthorityState::enable_loose_bodies)??;
    }
    Ok(handles)
}

/// 开服要驻留的区块：取存档里的；账号开服时出生点周围没存过的现生成。
pub(super) fn initial_chunks(
    cfg: &AuthorityConfig,
    positions: &BTreeSet<ChunkPos>,
    saved: &mut BTreeMap<ChunkPos, Chunk>,
) -> Result<BTreeMap<ChunkPos, Chunk>> {
    let mut out = BTreeMap::new();
    let mut generator = None;
    for pos in positions {
        let chunk = match saved.remove(pos) {
            Some(chunk) => chunk,
            // 单机存档只写改过的区块，账号开服时出生点周围多半要现生成。
            None if cfg.grants.directory().is_some() => {
                dim_build::loader(&mut generator, &cfg.save_dir)?
                    .load(*pos)
                    .with_context(|| format!("generate spawn chunk {pos:?}"))?
            }
            None => bail!("chunk {pos:?} is not saved"),
        };
        out.insert(*pos, chunk);
    }
    Ok(out)
}
