//! 权威服务安全边界落盘：在模拟线程上取好这一刻的状态，写盘可以交给另一个线程。
//!
//! 分三步：[`stage`] 把各状态域编码进一个批次、拷下脏区块；[`Batch::write`] 编码区块并提交
//! 一代，不碰模拟状态；[`settle`] 按结果登记已存或恢复成待存。同步存档三步连着做，
//! 后台存档（见 [`super::boundary_bg`]）把中间一步放到写盘线程上。

use super::boundary_dims::{stage_extra_dims, DimStage};
use super::state::AuthorityState;
use super::terrain::{TerrainSnapshot, TERRAIN_ID};
use crate::save_read::block_registry;
use anyhow::{anyhow, Context, Result};
use mw_runtime::World;
#[cfg(test)]
use mw_save::ChunkStore;
use mw_save::StateStore;
use mw_session::Server as SessionServer;
use mw_world::{Chunk, ChunkPos};
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

/// 取状态那一刻的脏区块拷贝。
pub(super) type Copies = Vec<(ChunkPos, Chunk)>;

/// 为了等世界通知送达，存档前最多多走几拍。
const SETTLE_TICKS: usize = 3;

/// 打开存档目录并在安全边界提交脏区块、会话账本与运行时系统域。
///
/// 还有世界通知没送达时先推进几拍再存（通知不进存档），所以暂停中存档也可能走一两拍。
pub(super) fn save_boundary(st: &mut AuthorityState, dir: &Path) -> Result<()> {
    super::boundary_bg::finish(st);
    for _ in 0..SETTLE_TICKS {
        if !awaiting(st) {
            break;
        }
        super::tick::tick(st)?;
    }
    let (batch, marks) = stage(st, dir)?;
    let (written, reused) = batch.write();
    settle(st, marks, written, reused)
}

#[cfg(test)]
use batch::put_all;
pub(super) use batch::{Batch, Reused};

mod batch;

/// 提交成功后要登记的内容。
pub(super) struct Marks {
    dir: std::path::PathBuf,
    players: Vec<(mw_player_store::PlayerState, u64)>,
    vitals: Vec<(u64, u64)>,
    diets: Vec<(u64, u64)>,
    chests: Option<u64>,
    chunks: Arc<Copies>,
    dims: Vec<DimStage>,
}

/// 把此刻的状态编码进一个批次。失败时一切仍是待存。
pub(super) fn stage(st: &mut AuthorityState, dir: &Path) -> Result<(Batch, Marks)> {
    let res = stage_all(st, dir);
    if res.is_err() {
        roll_back(st);
    }
    res
}

fn stage_all(st: &mut AuthorityState, dir: &Path) -> Result<(Batch, Marks)> {
    st.note_positions();
    if let Some(web) = &st.server.srv_world.web {
        web.shared().save();
    }
    let names = st.catalog.block_names.iter().skip(1).map(String::as_str);
    let reg = block_registry(std::iter::once("base:air").chain(names))?;
    let mut store = super::boundary_bg::open_or_reuse_store(st, dir, &reg)?;
    store.begin_batch();
    let players = super::players_io::stage_players(st, &mut store)?;
    st.dim.chests.catch_up_all(st.dim.world.now_ms());
    let (chests, deferred_chests) = match st.chests.stage_save_deferred() {
        Some((rev, d)) => (Some(rev), Some(d)),
        None => (None, None),
    };
    let vitals = st.life.vitals.stage_save(&mut store)?;
    let diets = st.life.diets.stage_save(&mut store)?;
    st.server.srv_world.save_rules(&mut store)?;
    // 按编号记物品的域靠这张表换版不错位。
    let order = mw_items::encode_order(st.players.registry());
    store.write_state(mw_items::ORDER_DOMAIN, &order)?;
    super::packs::save(&mut store, &st.world, &st.storage.pack_history)?;
    st.wildlife.save(&mut store)?;
    st.load_tickets.save(&mut store)?;
    st.circuit.save(&mut store)?;
    st.copper_golems.save(&mut store)?;
    st.tools.area.save(&mut store)?;
    st.decks.save(&mut store, &reg)?;
    st.story.voyage.save(&mut store)?;
    st.story.supply.save(&mut store)?;
    st.story.mainline.save(&mut store)?;
    st.story.quest.save(&mut store)?;
    st.tools.casting.save(&mut store)?;
    st.tools.campfires.save(&mut store)?;
    st.tools.omni.save(&mut store)?;
    st.tools.angling.save(&mut store)?;
    st.tools.relink.save(&mut store)?;
    st.tools.brewing.save(&mut store)?;
    st.tools.cauldrons.save(&mut store)?;
    st.tools.cartography.save(&mut store)?;
    if let Some(farm) = &st.farm {
        farm.save(&mut store)?;
    }
    if let Some(husbandry) = &st.husbandry {
        husbandry.save(&mut store)?;
    }
    if let Some(combat) = &st.combat {
        combat.save(&mut store)?;
    }
    if let Some(economy) = &st.packs.economy {
        economy.save(&mut store)?;
    }
    if let Some(waypoints) = &st.packs.waypoints {
        waypoints.save(&mut store)?;
    }
    if let Some(claims) = &st.packs.claims {
        claims.save(&mut store)?;
    }
    let deferred = st
        .factory
        .as_mut()
        .map(|factory| factory.save_deferred(&mut store))
        .transpose()?;
    // 玩家分片与世界同一批次提交，所以本代已含日志里到当前最后一条为止的全部记录。
    if let Some(log) = &st.storage.handoff {
        store.write_state(super::handoff::JOURNAL_DOMAIN, &log.state_bytes())?;
    }
    if let Some(maker) = &st.route.maker {
        maker.stage(&mut store)?;
    }
    let dims = stage_extra_dims(st, &mut store, &reg)?;
    let srv = Some(&st.online.srv_sessions);
    let main = stage_world(
        &st.world,
        &st.online.sessions,
        srv,
        &st.dirty_chunks,
        &mut store,
    )?;
    let main = Arc::new(main);
    let batch = Batch {
        store,
        main: Arc::clone(&main),
        dims: dims
            .iter()
            .map(|d| (d.dim.file_slug(), Arc::clone(&d.chunks)))
            .collect(),
        deferred,
        deferred_chests,
    };
    let marks = Marks {
        dir: dir.to_path_buf(),
        players,
        vitals,
        diets,
        chests,
        chunks: main,
        dims,
    };
    Ok((batch, marks))
}

pub(super) fn awaiting(st: &mut AuthorityState) -> bool {
    let waits = |st: &mut AuthorityState| st.world.awaited_events() > 0;
    waits(st) || (st.extra_dims().iter()).any(|dim| st.in_dim(dim, waits).unwrap_or(false))
}

/// 按写盘结果收尾，并把结果原样交回。
pub(super) fn settle(
    st: &mut AuthorityState,
    marks: Marks,
    written: Result<()>,
    reused: Option<Reused>,
) -> Result<()> {
    if written.is_err() {
        roll_back(st);
        return written;
    }
    if let Some(reused) = reused {
        if let Some(pages) = reused.block_pages {
            if let Some(factory) = &mut st.factory {
                factory.restore_block_pages(pages);
            }
        }
        if let Some(pages) = reused.chest_pages {
            st.chests.restore_pages(pages);
        }
        if marks.dir == st.storage.save_dir {
            st.storage.store = Some((marks.dir.clone(), reused.store));
        }
    }
    st.players.mark_saved(&marks.players);
    st.life.vitals.mark_saved(&marks.vitals);
    st.life.diets.mark_saved(&marks.diets);
    for d in marks.dims {
        let _ = st.in_dim(&d.dim, |st| {
            settle_chunks(&st.dim.world, &mut st.dim.dirty_chunks, &d.chunks);
            if let Some(rev) = d.chests {
                st.chests.mark_saved(rev);
            }
        });
    }
    settle_chunks(&st.dim.world, &mut st.dim.dirty_chunks, &marks.chunks);
    if let Some(rev) = marks.chests {
        st.chests.mark_saved(rev);
    }
    if let Some(log) = &mut st.storage.handoff {
        log.prune_after_checkpoint(&marks.dir);
    }
    Ok(())
}

/// 没写成：下次把可能漏掉的都重写一遍。脏区块和各修订本来就没动。
fn roll_back(st: &mut AuthorityState) {
    st.decks.save_failed();
    st.chests.save_failed();
    for dim in st.extra_dims() {
        let _ = st.in_dim(&dim, |st| {
            st.decks.save_failed();
            st.chests.save_failed();
        });
    }
}

/// 拷下 `dirty` 里仍驻留的区块。
pub(super) fn copy_dirty(world: &World, dirty: &BTreeSet<ChunkPos>) -> Result<Copies> {
    let chunks = resident(world)?;
    Ok(dirty
        .iter()
        .filter_map(|p| Some((*p, chunks.get(p)?.clone())))
        .collect())
}

/// 已写出的区块不再算脏；取拷贝之后又改过的留到下次，在那之前也不会被淘汰。
fn settle_chunks(world: &World, dirty: &mut BTreeSet<ChunkPos>, copies: &Copies) {
    let Ok(chunks) = resident(world) else { return };
    for (pos, saved) in copies {
        if chunks.get(pos).is_none_or(|now| now == saved) {
            dirty.remove(pos);
        }
    }
}

fn resident(world: &World) -> Result<&std::collections::BTreeMap<ChunkPos, Chunk>> {
    let snap = world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .context("missing terrain snapshot")?;
    Ok(&snap.1.chunks)
}

/// 会话账本与运行时系统域写进批次，返回脏区块的拷贝。
fn stage_world<S: StateStore>(
    world: &World,
    sessions: &SessionServer,
    srv_sessions: Option<&SessionServer>,
    dirty: &BTreeSet<ChunkPos>,
    store: &mut S,
) -> Result<Copies> {
    let copies = copy_dirty(world, dirty)?;
    store.write_state("authority-sessions", &sessions.operations().to_bytes())?;
    if let Some(srv) = srv_sessions {
        store.write_state("authority-server-cmds", &srv.operations().to_bytes())?;
    }
    world
        .save_at_boundary(store)
        .map_err(|e| anyhow!("save_at_boundary {e:?}"))?;
    Ok(copies)
}

/// 在给定存储上走完三步，只含世界部分；仅在全部落盘成功后清空脏集。
#[cfg(test)]
pub(in crate::authority) fn save_boundary_with<S: ChunkStore + StateStore>(
    world: &World,
    sessions: &SessionServer,
    dirty_chunks: &mut BTreeSet<ChunkPos>,
    store: &mut S,
) -> Result<()> {
    let copies = stage_world(world, sessions, None, dirty_chunks, store)?;
    put_all(store, &copies);
    store.flush()?;
    settle_chunks(world, dirty_chunks, &copies);
    Ok(())
}

#[cfg(test)]
mod tests;
