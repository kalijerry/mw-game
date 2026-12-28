//! 吸物箱与搬运棒头在服务端搬东西：记样与清除、放不下留余量、争抢结果、一次性吸取。

use super::vacuum_tests::{count, drops, server, spawn, step};
use super::FactoryHost;
use crate::authority::{
    chests::ChestHost,
    command::{AuthorityCommand, LOOK_NONE},
    exec::execute_command,
    grants::hash_ticket,
    pack_wire,
    players::Players,
    state::AuthorityState,
};
use mw_coord::Coord;
use mw_factory_host::{SNAPSHOT_CARD, VACUUM_BLOCK};
use mw_items::ItemStack;
use mw_runtime::{PackPlan, RawCmd};
use mw_session::{OpId, PlayerId};
use mw_world::ChunkPos;

const ME: PlayerId = PlayerId(13);
const KEY: [u8; 32] = [42; 32];
const A: [Coord; 3] = [2, 1, 1];
const B: [Coord; 3] = [3, 1, 1];

fn join(st: &mut AuthorityState) {
    st.grants
        .grant(hash_ticket(&KEY), ME, 1, ChunkPos::new(0, 0, 0))
        .unwrap();
    st.players.admit(ME, None, [1.5, 1.0, 1.5], 0);
}

fn send(st: &mut AuthorityState, op: u64, cmd: &AuthorityCommand) {
    let scope = st.route.dims.current(ME);
    let bytes = cmd.encode().unwrap();
    execute_command(st, &KEY, OpId(op), &scope, &bytes, cmd, cmd.chunk_pos()).unwrap();
}

fn use_on(pos: [Coord; 3]) -> AuthorityCommand {
    AuthorityCommand::Use {
        pos,
        face: 2,
        hand: 0,
        look: LOOK_NONE,
        expect_chunk_rev: 0,
    }
}

fn put(st: &mut AuthorityState, pos: [Coord; 3], stacks: &[(&str, u32)]) {
    let mut slots = vec![None; 27];
    for (slot, &(key, n)) in slots.iter_mut().zip(stacks) {
        let id = st.chests.items().id(key).unwrap();
        *slot = Some(ItemStack::new(id, n));
    }
    st.chests.containers.set_slots(pos, slots);
}

fn held_in(st: &AuthorityState, pos: [Coord; 3], key: &str) -> u32 {
    let id = st.chests.items().id(key).unwrap().0;
    st.chests.containers.get(pos).map_or(0, |c| c.count_of(id))
}

fn left(st: &AuthorityState) -> u32 {
    drops(st).drops.iter().map(|d| d.count).sum()
}

fn pulse(st: &mut AuthorityState) {
    for _ in 0..10 {
        step(st);
    }
}

#[test]
fn a_card_records_the_chest_samples_and_a_second_use_clears_them() {
    let mut st = server(&[], 50, 1);
    join(&mut st);
    st.players.give(ME, SNAPSHOT_CARD, 1, 0).unwrap();
    st.players.give(ME, "chest_vacuum", 1, 0).unwrap();
    // 卡在第一格拿在手上；放置指令按方块名从背包里扣箱子。
    let place = AuthorityCommand::PlaceBlock {
        pos: A,
        block: VACUUM_BLOCK.into(),
    };
    send(&mut st, 1, &place);
    put(&mut st, A, &[("copper_ore", 1)]);
    send(&mut st, 2, &use_on(A));
    let allow = st.factory.as_ref().unwrap().state.vacuum.allow(A);
    assert_eq!(allow, Some(["copper_ore".to_owned()].as_slice()));
    put(&mut st, A, &[]);
    // 铜矿是第 0 种，铁矿是第 1 种。
    spawn(&mut st, 1300, 0, 5, 0);
    spawn(&mut st, 4500, 1, 8, 0);
    pulse(&mut st);
    assert_eq!((count(&st, A), left(&st)), (5, 8));
    send(&mut st, 3, &use_on(A));
    assert_eq!(st.factory.as_ref().unwrap().state.vacuum.allow(A), None);
    let card = st.players.registry().id(SNAPSHOT_CARD).unwrap();
    let core = st.players.state.core(ME.0).unwrap();
    assert_eq!(core.active().inv.count(card), 1);
    pulse(&mut st);
    assert_eq!((count(&st, A), left(&st)), (13, 0));
}

#[test]
fn a_full_chest_leaves_the_same_pile_and_takes_it_once_there_is_room() {
    let mut st = server(&[A], 50, 1);
    let mut stacks = vec![("iron_ore", 64); 26];
    stacks.push(("copper_ore", 61));
    put(&mut st, A, &stacks);
    // 起点抬高：几拍里一直下落，仍在吸取范围内。
    let rev = st.world.revision(mw_mod_drops::DROPS_ID).unwrap();
    st.world
        .submit(RawCmd {
            target: mw_mod_drops::DROPS_ID.into(),
            player: 77,
            op: rev + 1,
            expected_revision: rev,
            payload: b"spawn 3500 6500 1500 0 0 0 0 8 0".to_vec(),
        })
        .unwrap();
    let id = drops(&st).drops[0].id;
    pulse(&mut st);
    assert_eq!(held_in(&st, A, "copper_ore"), 64);
    assert_eq!((drops(&st).drops[0].id, left(&st)), (id, 5));
    stacks[26] = ("copper_ore", 59);
    put(&mut st, A, &stacks);
    pulse(&mut st);
    assert_eq!((held_in(&st, A, "copper_ore"), left(&st)), (64, 0));
}

#[test]
fn contested_pile_agrees_across_tick_lengths_and_threads() {
    for (dt, threads) in [(50, 1), (500, 4), (1000, 2)] {
        let mut st = server(&[B, A], dt, threads);
        spawn(&mut st, 5500, 0, 9, 0);
        while st.world.now_ms() < 1000 {
            step(&mut st);
        }
        let got = (count(&st, A), count(&st, B), left(&st));
        assert_eq!(got, (9, 0, 0), "{dt}ms {threads}");
    }
}

#[test]
fn a_gather_wand_pulls_same_kind_drops_into_the_chest_once() {
    use mw_sandbox::wand;
    let mut st = server(&[A], 50, 1);
    // 谐导棒要全部玩法包里的物品。
    let all = PackPlan {
        ordered: mw_packs::builtin().manifests(),
    };
    let (items, recipes) = pack_wire::catalog(&all, None, &[], &Default::default()).unwrap();
    st.chests = ChestHost::new(items.clone());
    st.players = Players::new(items, recipes);
    let (items, recipes) = pack_wire::build(&all).unwrap();
    let reg = super::domain_tests::registry();
    st.factory = Some(FactoryHost::open(&reg, items, &recipes, 1, None, 0).unwrap());
    st.sync_factory().unwrap();
    // 名单为空：吸物箱自己什么都不吸，进箱的只能是棒头拉来的。
    let site = &mut st.factory.as_mut().unwrap().state.vacuum;
    assert!(site.set_allow(A, Some(vec![])));
    put(&mut st, A, &[("copper_ore", 1)]);
    join(&mut st);

    let mut core = st.players.state.core(ME.0).unwrap().clone();
    let reg = st.players.registry();
    let inv = &mut core.active_mut().inv;
    inv.set(0, Some(ItemStack::new(reg.id("wand_t1").unwrap(), 1)));
    let focus = reg.id("wand_focus_gather").unwrap();
    inv.set(1, Some(ItemStack::new(focus, 1)));
    for edit in wand::install(reg, inv, 1).unwrap() {
        inv.set(edit.slot, edit.stack);
    }
    let (edit, _) = wand::charge(reg, inv, 0, [9; 4]).unwrap();
    inv.set(edit.slot, edit.stack);
    let stock = |s: ItemStack| wand::wand(reg, s).unwrap().1.stock.iter().sum::<u32>();
    let before = stock(inv.get(0).unwrap());
    st.players.state.insert(ME.0, core, 0);

    spawn(&mut st, 5500, 0, 5, 0);
    spawn(&mut st, 4500, 1, 8, 0);
    spawn(&mut st, 9500, 0, 2, 0);
    send(&mut st, 1, &use_on(A));
    step(&mut st);
    assert_eq!((count(&st, A), left(&st)), (6, 10));
    let core = st.players.state.core(ME.0).unwrap();
    let held = core.active().inv.get(0).unwrap();
    let after = wand::wand(st.players.registry(), held).unwrap().1;
    assert!(after.stock.iter().sum::<u32>() < before);
}
