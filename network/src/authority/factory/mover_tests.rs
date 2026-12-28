//! 整体搬迁器：走使用命令拿起和放下机器，核对内容不多不少、被拒时什么都不变。

use super::domain_tests::{ore_in_machine, registry, whole_plan};
use super::exec_tests::{cmd, send, state_published, Published, ME};
use crate::authority::command::{AuthorityCommand, LOOK_NONE};
use crate::authority::exec::execute_command;
use crate::authority::grants::hash_ticket;
use crate::authority::handoff::HandoffLog;
use crate::authority::handoff_replay::recover;
use crate::authority::pack_wire;
use crate::authority::players::Players;
use crate::authority::publish::build_publications;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use mw_coord::Coord;
use mw_mod_factory::Kind;
use mw_mod_player::{Op, PlayerRead};
use mw_runtime::action::ResKey;
use mw_sandbox::mover;
use mw_session::OpId;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, NameTable, AIR};
use std::collections::BTreeMap;
use std::sync::Arc;

use super::domain_tests::POS;

const KEY: [u8; 32] = [44; 32];
const OTHER: u64 = 99;

/// 一台装着 `ore` 个铜矿的粉碎机，玩家主手拿着空搬迁器。
fn start(ore: u32) -> AuthorityState {
    start_on(ore, registry().lookup("base:crusher").unwrap())
}

fn start_on(ore: u32, block: mw_world::BlockId) -> AuthorityState {
    start_with(ore, block, Default::default())
}

fn start_with(ore: u32, block: mw_world::BlockId, seen: Published) -> AuthorityState {
    let mut st = state_published(1, block, seen);
    // 搬迁器是魔法分片里的物品，背包要按整套玩法包建表。
    let (items, recipes) = pack_wire::build(&whole_plan()).unwrap();
    st.players = Players::new(Arc::new(items), Arc::new(recipes));
    st.players.admit(ME, None, [1.5, 1.0, 1.5], 0);
    if ore > 0 {
        st.players.give(ME, "copper_ore", ore, 0).unwrap();
        send(&mut st, 1, &cmd(Kind::Insert, "copper_ore", ore, 0)).unwrap();
    }
    st.grants
        .grant(hash_ticket(&KEY), ME, 1, ChunkPos::new(0, 0, 0))
        .unwrap();
    st.players.give(ME, "machine_mover", 1, 0).unwrap();
    st.step_world().unwrap();
    st
}

fn use_on(st: &mut AuthorityState, op: u64, pos: [Coord; 3], face: u8) -> bool {
    let cmd = AuthorityCommand::Use {
        pos,
        face,
        hand: 0,
        look: LOOK_NONE,
        expect_chunk_rev: 0,
    };
    let scope = st.route.dims.current(ME);
    let bytes = cmd.encode().unwrap();
    let done = execute_command(st, &KEY, OpId(op), &scope, &bytes, &cmd, cmd.chunk_pos());
    st.step_world().unwrap();
    if let Err(e) = &done {
        eprintln!("use: {e:?}");
    }
    done.is_ok()
}

fn solid_at(st: &AuthorityState, [x, y, z]: [Coord; 3]) -> bool {
    let (_, snap) = st.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID).unwrap();
    let pos = BlockPos::new(x, y, z);
    snap.chunks[&pos.chunk()].get(pos.local()) != AIR
}

fn loaded(st: &AuthorityState) -> bool {
    let reg = st.players.registry();
    let snap = st.players.snap(ME, None::<[f64; 3]>);
    let core = PlayerRead::core(&snap, ME.0).unwrap();
    let held = core.active().held().expect("mover");
    mover::load(reg, held).is_some()
}

fn held_data(st: &AuthorityState) -> mw_items::ItemStack {
    let snap = st.players.snap(ME, None::<[f64; 3]>);
    let core = PlayerRead::core(&snap, ME.0).unwrap();
    core.active().held().expect("mover")
}

/// 把手里的搬迁器换回 `copy` 那一刻的样子，相当于多出来的一把。
fn set_held_data(st: &mut AuthorityState, copy: mw_items::ItemStack) {
    let reg = st.players.registry();
    let key = |s: mw_items::ItemStack| {
        let data = s.data.map(|d| (*reg.item_data(d)).clone());
        ResKey::new(
            reg.get(s.item).key.clone(),
            data.unwrap_or_default().into_iter().collect(),
        )
    };
    let op = Op::SwapOne {
        slot: 0,
        from: key(held_data(st)),
        to: key(copy),
    };
    let stage = st.players.plan(ME, op, None).unwrap();
    st.players.commit_player(ME, stage, 0);
}

fn here() -> [Coord; 3] {
    [POS.x, POS.y, POS.z]
}

/// 点机器的某一面放下时落到的格子（面 0 是 +x）。
fn beside() -> [Coord; 3] {
    [POS.x + 1, POS.y, POS.z]
}

fn ore_at(st: &mut AuthorityState, at: [Coord; 3]) -> u32 {
    st.sync_factory().unwrap();
    let host = st.factory.as_mut().unwrap().state_mut();
    let ore = host.industry.items().id("copper_ore").unwrap().0;
    host.industry
        .with_machine(BlockPos::new(at[0], at[1], at[2]), |m| m.input.count(ore))
        .unwrap_or(0)
}

#[test]
fn a_machine_moves_with_its_contents_and_nothing_is_copied() {
    let mut st = start(5);
    let before = ore_in_machine(st.factory.as_mut().unwrap());
    assert!(before > 0);
    assert!(use_on(&mut st, 2, here(), 0));
    assert!(loaded(&st));
    assert!(!solid_at(&st, here()), "原地拆掉");
    assert_eq!(ore_at(&mut st, here()), 0, "原地清空");
    assert!(
        st.factory.as_ref().unwrap().pending.is_empty(),
        "没有掉出来"
    );
    // 放到 +x 旁边的空格：点脚下那一格的侧面。
    let floor = [POS.x, POS.y, POS.z];
    assert!(use_on(&mut st, 3, floor, 0));
    assert!(!loaded(&st));
    assert!(solid_at(&st, beside()));
    assert_eq!(ore_at(&mut st, beside()), before);
    assert!(st.factory.as_ref().unwrap().pending.is_empty());
}

#[test]
fn a_refused_placement_keeps_the_machine_in_hand() {
    let mut st = start(5);
    assert!(use_on(&mut st, 2, here(), 0));
    // -x 那一格站着玩家。
    assert!(use_on(&mut st, 3, here(), 1));
    assert!(loaded(&st));
    assert!(!solid_at(&st, [POS.x - 1, POS.y, POS.z]));
    assert!(use_on(&mut st, 4, here(), 0));
    assert_eq!(ore_at(&mut st, beside()), 5);
}

#[test]
fn a_copied_mover_places_nothing_twice() {
    let mut st = start(5);
    assert!(use_on(&mut st, 2, here(), 0));
    let copy = held_data(&st);
    assert!(use_on(&mut st, 3, here(), 0));
    set_held_data(&mut st, copy);
    let above = [POS.x, POS.y + 1, POS.z];
    assert!(use_on(&mut st, 4, here(), 2));
    assert!(!solid_at(&st, above), "复制出来的搬迁器摆不出第二台");
    assert_eq!(ore_at(&mut st, beside()), 5);
}

#[test]
fn a_machine_someone_else_is_looking_at_stays_put() {
    let mut st = start(5);
    let now = st.world.now_ms();
    st.factory.as_ref().unwrap().note_viewer(here(), OTHER, now);
    assert!(use_on(&mut st, 2, here(), 0));
    assert!(!loaded(&st));
    assert!(solid_at(&st, here()));
    assert_eq!(ore_at(&mut st, here()), 5);
}

#[test]
fn a_locked_or_multiblock_machine_stays_put() {
    let reg = registry();
    let controller = {
        let st = start(0);
        let host = st.factory.as_ref().unwrap();
        (1..reg.len() as u32)
            .map(mw_world::BlockId)
            .find(|&b| host.state.structures.is_controller(b))
            .expect("玩法包里有多方块控制器")
    };
    let mut st = start_on(0, controller);
    assert!(use_on(&mut st, 2, here(), 0));
    assert!(!loaded(&st));
    assert!(solid_at(&st, here()));
}

/// 把第 0 个区块标成已驻留：测试宿主没有区块来源，重放地形要它。
fn published() -> Published {
    let reg = registry();
    let mut chunk = Chunk::filled(AIR);
    let block = reg.lookup("base:crusher").unwrap();
    chunk.set(POS.local(), block);
    let chunks = BTreeMap::from([(ChunkPos::new(0, 0, 0), chunk)]);
    let names = (0..=block.0)
        .map(|i| reg.def(mw_world::BlockId(i)).unwrap().name.to_string())
        .collect();
    let all = chunks.keys().copied().collect();
    let (published, _) = build_publications(
        &all,
        (1, 0),
        &chunks,
        None,
        &Arc::new(NameTable::from_names(names)),
        &Arc::new(NameTable::from_names(vec!["base:copper_ore".to_owned()])),
        true,
    )
    .unwrap();
    Arc::new(std::sync::RwLock::new(published))
}

#[test]
fn replaying_the_journal_after_a_crash_keeps_one_copy() {
    let journal = tempfile::tempdir().unwrap();
    let mut live = start(5);
    live.storage.handoff = Some(HandoffLog::open(journal.path()).unwrap());
    assert!(use_on(&mut live, 2, here(), 0));
    assert!(use_on(&mut live, 3, here(), 0));

    let mut after = start_with(5, registry().lookup("base:crusher").unwrap(), published());
    after.storage.handoff = live.storage.handoff.take();
    recover(&mut after, 0).unwrap();
    after.step_world().unwrap();
    assert!(!loaded(&after));
    assert!(!solid_at(&after, here()));
    assert_eq!(ore_at(&mut after, here()), 0);
    assert_eq!(ore_at(&mut after, beside()), 5);
    assert!(after.factory.as_ref().unwrap().pending.is_empty());
}
