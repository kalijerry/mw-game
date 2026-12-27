//! 联机照明棒头：走使用命令点实心方块顶面，服务端地形里立起火把、扣掉炽谐质。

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
use mw_runtime::{action::ResKey, ModuleSet, WorldConfig};
use mw_sandbox::wand::{wand, Focus};
use mw_session::{OpId, PlayerId};
use mw_world::{BlockDef, BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, NameTable, AIR};
use std::sync::Arc;

const ME: PlayerId = PlayerId(13);
const KEY: [u8; 32] = [43; 32];
const FLOOR: [Coord; 3] = [2, 1, 1];

/// 面前一块石头，玩家主手一根装着照明棒头、带 `heat` 点炽的棒。
fn start(heat: u32) -> (AuthorityState, BlockId) {
    let mut reg = registry_of(&whole_plan());
    // 玩法包的方块表里没有底座方块，这两种补登记。
    let mut id = |name: &str| {
        let known = reg.lookup(name);
        known.unwrap_or_else(|| reg.register(BlockDef::solid(name, 1)).unwrap())
    };
    let (stone, torch) = (id("base:stone"), id("base:torch"));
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
    st.players = Players::new(Arc::new(items), Arc::new(recipes));
    st.grants
        .grant(hash_ticket(&KEY), ME, 1, ChunkPos::new(0, 0, 0))
        .unwrap();
    st.players.admit(ME, None, [1.5, 1.0, 1.5], 0);
    st.players.give(ME, "wand_t1", 1, 0).unwrap();

    // 照明棒头排第四，后面四个数是刚、流、炽、蚀的存量。
    let mut data = vec![4];
    data.extend([0, 0, heat, 0].iter().flat_map(|n: &u32| n.to_le_bytes()));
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
    let scope = st.dims.current(ME);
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

fn heat_left(st: &AuthorityState) -> u32 {
    let items = st.players.registry();
    let snap = st.players.snap(ME, None::<[f64; 3]>);
    let core = PlayerRead::core(&snap, ME.0).unwrap();
    let held = core.active().held().expect("wand");
    let (_, state) = wand(items, held).expect("wand state");
    assert_eq!(state.focus, Some(Focus::Light));
    state.stock[2]
}

#[test]
fn the_light_focus_stands_a_torch_on_the_block_and_spends_heat() {
    let (mut st, torch) = start(10);
    assert_eq!(above(&st), Some(AIR));
    assert!(use_floor(&mut st));
    assert_eq!(above(&st), Some(torch));
    assert_eq!(heat_left(&st), 8);
}

#[test]
fn an_empty_wand_places_nothing() {
    let (mut st, _) = start(1);
    // 没有别的右键能接手，命令整条被拒。
    assert!(!use_floor(&mut st));
    assert_eq!(above(&st), Some(AIR));
    assert_eq!(heat_left(&st), 1);
}
