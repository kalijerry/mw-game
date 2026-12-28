//! 联机照明、换位、铺设棒头：走使用命令点方块，核对服务端地形、背包和扣掉的谐质。

use super::domain_tests::{registry_of, whole_plan};
use crate::authority::{
    command::{AuthorityCommand, LOOK_NONE},
    exec::execute_command,
    grants::hash_ticket,
    pack_wire,
    players::Players,
    state::AuthorityState,
    terrain::{TerrainModule, TerrainSnapshot, TERRAIN_ID},
};
use mw_coord::Coord;
use mw_mod_player::{Op, PlayerRead};
use mw_runtime::{action::ResKey, MemoryStore, ModuleSet, WorldConfig};
use mw_sandbox::wand::{wand, Focus};
use mw_session::{OpId, PlayerId};
use mw_world::{BlockDef, BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, NameTable, AIR};
use std::sync::Arc;

const ME: PlayerId = PlayerId(13);
const KEY: [u8; 32] = [43; 32];
const FLOOR: [Coord; 3] = [2, 1, 1];

/// 照明、换位、铺设棒头的编号和各自耗的那种基谐（刚、流、炽、蚀的下标）。
const LIGHT: (u8, Focus, usize) = (4, Focus::Light, 2);
const SWAP: (u8, Focus, usize) = (5, Focus::Swap, 0);
const FILL: (u8, Focus, usize) = (6, Focus::Fill, 1);

/// 面前一块石头，玩家主手一根装着 `focus`、带 `charge` 点对应基谐的棒。
fn start(focus: (u8, Focus, usize), charge: u32) -> (AuthorityState, BlockId) {
    let mut reg = registry_of(&whole_plan());
    // 玩法包的方块表里没有底座方块，这两种补登记。
    let mut id = |name: &str| {
        let known = reg.lookup(name);
        known.unwrap_or_else(|| reg.register(BlockDef::solid(name, 1)).unwrap())
    };
    let (stone, torch) = (id("base:stone"), id("base:torch"));
    id("base:sand");
    let names = Arc::new(NameTable::from_registry(&reg));
    let mut chunk = Chunk::filled(AIR);
    chunk.set(BlockPos::new(FLOOR[0], FLOOR[1], FLOOR[2]).local(), stone);
    let mut set = ModuleSet::new();
    set.add(TerrainModule::new(
        (*names).clone(),
        [(ChunkPos::new(0, 0, 0), chunk)].into(),
    ));
    let world = set.build(WorldConfig::default()).unwrap();
    let raw = Arc::new(NameTable::from_names(vec!["base:wand_t1".to_owned()]));
    let mut st =
        AuthorityState::for_test(world, names, raw, Default::default(), Default::default());
    let (items, recipes) = pack_wire::build(&whole_plan()).unwrap();
    st.catalog.block_table = pack_wire::open(
        &whole_plan(),
        &mut MemoryStore::default(),
        &items,
        (&st.catalog.block_names, &reg),
        1,
        0,
    )
    .unwrap()
    .1;
    st.players = Players::new(Arc::new(items), Arc::new(recipes));
    st.grants
        .grant(hash_ticket(&KEY), ME, 1, ChunkPos::new(0, 0, 0))
        .unwrap();
    st.players.admit(ME, None, [1.5, 1.0, 1.5], 0);
    st.players.give(ME, "wand_t1", 1, 0).unwrap();

    let mut stock = [0u32; 4];
    stock[focus.2] = charge;
    let mut data = vec![focus.0];
    data.extend(stock.iter().flat_map(|n| n.to_le_bytes()));
    let item = "wand_t1";
    let fitted = Op::SwapOne {
        slot: 0,
        from: ResKey::new(item, Vec::new()),
        to: ResKey::new(item, vec![("magic.wand".into(), data)]),
    };
    let stage = st.players.plan(ME, fitted, None).unwrap();
    st.players.commit_player(ME, stage, 0);
    (st, torch)
}

fn use_floor(st: &mut AuthorityState) -> bool {
    let cmd = AuthorityCommand::Use {
        pos: FLOOR,
        face: 2,
        hand: 0,
        look: LOOK_NONE,
        expect_chunk_rev: 0,
    };
    let scope = st.route.dims.current(ME);
    let bytes = cmd.encode().unwrap();
    let done = execute_command(st, &KEY, OpId(1), &scope, &bytes, &cmd, cmd.chunk_pos());
    st.step_world().unwrap();
    done.is_ok()
}

fn above(st: &AuthorityState) -> Option<BlockId> {
    let (_, snap) = st.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID).unwrap();
    let pos = BlockPos::new(FLOOR[0], FLOOR[1] + 1, FLOOR[2]);
    Some(snap.chunks.get(&ChunkPos::new(0, 0, 0))?.get(pos.local()))
}

fn left(st: &AuthorityState, focus: (u8, Focus, usize)) -> u32 {
    let items = st.players.registry();
    let snap = st.players.snap(ME, None::<[f64; 3]>);
    let core = PlayerRead::core(&snap, ME.0).unwrap();
    let held = core.active().held().expect("wand");
    let (_, state) = wand(items, held).expect("wand state");
    assert_eq!(state.focus, Some(focus.1));
    state.stock[focus.2]
}

#[test]
fn the_light_focus_stands_a_torch_on_the_block_and_spends_heat() {
    let (mut st, torch) = start(LIGHT, 10);
    assert_eq!(above(&st), Some(AIR));
    assert!(use_floor(&mut st));
    assert_eq!(above(&st), Some(torch));
    assert_eq!(left(&st, LIGHT), 8);
}

#[test]
fn an_empty_wand_places_nothing() {
    let (mut st, _) = start(LIGHT, 1);
    // 没有别的右键能接手，命令整条被拒。
    assert!(!use_floor(&mut st));
    assert_eq!(above(&st), Some(AIR));
    assert_eq!(left(&st, LIGHT), 1);
}

fn count(st: &AuthorityState, item: &str) -> u32 {
    let id = st.players.registry().id(item).unwrap();
    let snap = st.players.snap(ME, None::<[f64; 3]>);
    PlayerRead::core(&snap, ME.0)
        .unwrap()
        .active()
        .inv
        .count(id)
}

fn block(st: &AuthorityState, [x, y, z]: [Coord; 3]) -> String {
    let (_, snap) = st.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID).unwrap();
    let pos = BlockPos::new(x, y, z);
    let id = snap.chunks[&pos.chunk()].get(pos.local());
    st.catalog.block_names[id.0 as usize].to_string()
}

#[test]
fn the_fill_focus_lays_the_same_block_from_the_bag() {
    let (mut st, _) = start(FILL, 5);
    st.players.give(ME, "stone", 5, 0).unwrap();
    assert!(use_floor(&mut st));
    let stones = (1..=3)
        .flat_map(|x| (0..=2).map(move |z| [x, FLOOR[1] + 1, z]))
        .filter(|&c| block(&st, c) == "base:stone")
        .count();
    assert_eq!((stones, count(&st, "stone")), (5, 0));
    assert_eq!(left(&st, FILL), 2);
}

#[test]
fn the_swap_focus_trades_the_clicked_block_for_one_in_the_hotbar() {
    let (mut st, _) = start(SWAP, 5);
    st.players.give(ME, "sand", 3, 0).unwrap();
    assert!(use_floor(&mut st));
    assert_eq!(block(&st, FLOOR), "base:sand");
    assert_eq!((count(&st, "sand"), count(&st, "stone")), (2, 1));
    assert_eq!(left(&st, SWAP), 3);
}
