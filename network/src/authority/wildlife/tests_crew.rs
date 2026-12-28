//! 服务端工程单位：挖填与物料守恒、权限、停工、广播、存档与崩溃恢复。
mod build;
mod hall;
mod instant;
mod restart;
mod rights;
mod robots;
mod stress;

use super::*;
use crate::authority::command::{AuthorityCommand, CommandReceipt};
use crate::authority::exec_crew::run_crew;
use crate::authority::handoff::HandoffLog;
use crate::authority::handoff_replay::recover;
use crate::authority::hash_ticket;
use crate::authority::publish::build_publications;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::bulk::group;
use crate::authority::terrain::{TerrainModule, TERRAIN_ID};
use mw_command::Area;
use mw_coord::coord;
use mw_crew::{Job, Order, DRONES, DRONE_KIND, TRUCK_KIND};
use mw_mod_containers::Chest;
use mw_mod_player::Mode;
use mw_runtime::{MemoryStore, ModuleSet, WorldConfig};
use mw_session::{Digest, OpId, Phase, PlayerId};
use mw_world::{BlockId, Chunk, Coord, NameTable};
use std::collections::BTreeMap;
use std::sync::Arc;
mod digging_moves_every_block_into_the_depot_ops;

const NAMES: [&str; 7] = [
    "air",
    "stone",
    "dirt",
    "command_post",
    "work_depot",
    "chest",
    "crusher_t1",
];
const AIR: BlockId = BlockId(0);
const STONE: BlockId = BlockId(1);
const DIRT: BlockId = BlockId(2);
const POST: BlockId = BlockId(3);
const DEPOT: BlockId = BlockId(4);
const CHEST: BlockId = BlockId(5);
const MACHINE: BlockId = BlockId(6);
const P: PlayerId = PlayerId(1);
const Q: PlayerId = PlayerId(2);
const POST_AT: [Coord; 3] = [2, 16, 2];
const DEPOT_AT: [Coord; 3] = [4, 16, 2];
/// 工程仓格数。
const SLOTS: usize = 27;

/// `side`² 个区块的平地：y=15 是最高一层泥土，下面是石头，上面一层区块是空气。
/// 1 号玩家能改全部区块，站在指挥台边；2 号只能改原点那一列。
fn host(side: i32) -> AuthorityState {
    host_with(side, &NAMES)
}

/// 同 [`host`]，方块表换成 `blocks`，开头须是 [`NAMES`]。
fn host_with(side: i32, blocks: &[&str]) -> AuthorityState {
    let table = |v: &[&str]| {
        let names = v.iter().map(|n| format!("base:{n}")).collect();
        Arc::new(NameTable::from_names(names))
    };
    let (names, items) = (table(blocks), table(&["cobble", "stone"]));
    let mut ground = Chunk::filled(STONE);
    for i in 0..256 {
        ground.set(
            mw_world::LocalPos::new((i % 16) as u8, 15, (i / 16) as u8),
            DIRT,
        );
    }
    let mut chunks = BTreeMap::new();
    for i in 0..side * side {
        let (x, z) = (i % side, i / side);
        chunks.insert(ChunkPos::new(coord(x), 0, coord(z)), ground.clone());
        chunks.insert(ChunkPos::new(coord(x), 1, coord(z)), Chunk::default());
    }
    let mut grants = AuthorityGrants::new();
    for &at in chunks.keys() {
        grants.grant(hash_ticket(&[1; 32]), P, 1, at).unwrap();
        if (at.x, at.z) == (0, 0) {
            grants.grant(hash_ticket(&[2; 32]), Q, 1, at).unwrap();
        }
    }
    let mut set = ModuleSet::new();
    set.add(TerrainModule::new((*names).clone(), chunks));
    set.add(mw_mod_drops::DropsModule);
    let config = WorldConfig {
        tick_ms: 50,
        ..Default::default()
    };
    let world = set.build(config).unwrap();
    let chunks = &world
        .snapshot_of::<crate::authority::terrain::TerrainSnapshot>(TERRAIN_ID)
        .unwrap()
        .1
        .chunks;
    let all: BTreeSet<ChunkPos> = chunks.keys().copied().collect();
    let (published, drops) =
        build_publications(&all, (1, 0), chunks, None, &names, &items, true).unwrap();
    let published = Arc::new(std::sync::RwLock::new(published));
    let mut st = AuthorityState::for_test(world, names, items, published, drops);
    st.catalog.explicit_items = true;
    st.grants = grants;
    all.into_iter().for_each(|at| st.wildlife.load(at));
    let set = [(POST_AT, POST), (DEPOT_AT, DEPOT)];
    st.land_bulk(&group(&set)).unwrap();
    let empty = Chest::from_slots(vec![None; SLOTS], st.chests.items().clone());
    st.chests.containers.insert(DEPOT_AT, empty);
    for player in [P, Q] {
        st.admit_player(player, None, [2.5, 16.0, 3.5], 0);
        st.stand_for_test(player, [2.5, 16.0, 3.5]);
    }
    st
}

fn run(st: &mut AuthorityState, ticks: u32) {
    for _ in 0..ticks {
        st.world.advance(50).unwrap();
        st.wildlife.tick(50).unwrap();
        st.step_nature().unwrap();
    }
}

/// 推进到这名玩家收工，最多 `ticks` 刻。
fn run_out(st: &mut AuthorityState, player: PlayerId, ticks: u32) {
    for _ in 0..ticks {
        if st.crew_remaining(player) == 0 {
            return;
        }
        run(st, 1);
    }
    panic!("还剩 {} 格", st.crew_remaining(player));
}

fn send(st: &mut AuthorityState, who: PlayerId, op: u64, order: Order) -> Result<CommandReceipt> {
    let cmd = AuthorityCommand::Crew {
        post: POST_AT,
        order,
    };
    if matches!(st.online.sessions.phase(who), Phase::Suspended { .. }) {
        st.online.sessions.resume(who, 1, 0, 0, 0).unwrap();
    } else {
        st.online.sessions.secure_verified(who);
        st.online.sessions.authenticated(who, 1).unwrap();
    }
    let digest = Digest(op);
    st.online.sessions.submit(who, OpId(op), digest).unwrap();
    run_crew(st, &[who.0 as u8; 32], (who, OpId(op), digest), &cmd, 0)
}

fn work(min: [mw_world::Coord; 2], max: [mw_world::Coord; 2], job: Job) -> Order {
    Order::Work(vec![(Area { min, max }, job)])
}

fn hold(st: &mut AuthorityState, who: PlayerId, item: &str, count: u32) {
    st.players.give(who, item, count, 0).unwrap();
}

fn creative(st: &mut AuthorityState, who: PlayerId) {
    let mut core = st.players.core(who).unwrap().clone();
    core.mode = Mode::Creative;
    st.players.state.insert(who.0, core, 0);
}

fn stock(st: &AuthorityState, item: &str) -> u32 {
    let items = st.chests.items();
    let id = items.id(item).unwrap();
    let slots = st.chests.containers.get(DEPOT_AT).unwrap().slots();
    let same = slots.iter().flatten().filter(|s| s.item == id);
    same.map(|s| s.count).sum()
}

fn put_stock(st: &mut AuthorityState, item: &str, count: u32) {
    let add = [(item.to_owned(), count)];
    let stage =
        mw_mod_containers::supply_stage(&st.chests.containers, DEPOT_AT, &add, None).unwrap();
    st.chests.commit(stage, 0);
}

fn told(st: &AuthorityState, who: PlayerId) -> String {
    let batch = st.online.chat.poll_since(who, 0, 64);
    let texts: Vec<_> = batch.messages.iter().map(|m| m.text.clone()).collect();
    texts.join("\n")
}

fn units(st: &AuthorityState) -> (usize, usize) {
    let names = st.wildlife.actors.names();
    let count = |kind| {
        let book = st.wildlife.actors.book();
        book.active()
            .filter(|r| names.name(r.kind) == Some(kind))
            .count()
    };
    (count(DRONE_KIND), count(TRUCK_KIND))
}
