//! 创造模式带数据选取与镜像雕刻服务端权限回归测试。

use super::*;
use crate::authority::command::AuthorityCommand;
use crate::authority::exec::execute_command;
use crate::authority::grants::{hash_ticket, CommandPerm};
use crate::authority::sculpt::execute_sculpt;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::TerrainModule;
use crate::dimension::DimScope;
use mw_items::{ItemStack, PlayerInv};
use mw_mod_containers::{Chest, ContainersStage, Write, CHEST_SLOTS};
use mw_mod_player::Mode;
use mw_runtime::{ModuleSet, WorldConfig};
use mw_session::{OpId, PlayerId};
use mw_world::{BlockPos, Chunk, ChunkPos, NameTable};
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

fn rig() -> (AuthorityState, tempfile::TempDir, [u8; 32], PlayerId) {
    let names = NameTable::from_names(vec![
        "base:air".into(),
        "base:stone".into(),
        "base:chest".into(),
    ]);
    let mut chunk = Chunk::default();
    chunk.set(BlockPos::new(2, 1, 2).local(), mw_world::BlockId(2));
    chunk.set(BlockPos::new(3, 1, 2).local(), mw_world::BlockId(1));
    let mut chunks = BTreeMap::new();
    chunks.insert(ChunkPos::new(0, 0, 0), chunk);
    chunks.insert(ChunkPos::new(-1, 0, 0), Chunk::default());
    let mut set = ModuleSet::new();
    set.add(TerrainModule::new(names.clone(), chunks));
    let world = set.build(WorldConfig::default()).unwrap();
    let mut st = AuthorityState::for_test(
        world,
        Arc::new(names),
        Arc::new(NameTable::from_names(Vec::new())),
        Arc::new(RwLock::new(BTreeMap::new())),
        BTreeMap::new(),
    );
    let dir = tempfile::tempdir().unwrap();
    st.storage.save_dir = dir.path().to_path_buf();
    let player = PlayerId(7);
    let ticket = [0x77u8; 32];
    st.grants
        .grant(hash_ticket(&ticket), player, 1, ChunkPos::new(0, 0, 0))
        .unwrap();
    st.grants
        .grant(hash_ticket(&ticket), player, 1, ChunkPos::new(-1, 0, 0))
        .unwrap();
    st.players.admit(player, None, [2.5, 0.0, 2.5], 0);
    st.ensure_player(player, &ticket, 0).unwrap();
    (st, dir, ticket, player)
}

#[test]
fn pick_block_codec_round_trips_and_rejects_malformed_inputs() {
    let cmd = AuthorityCommand::PickBlock {
        pos: [12, 34, -56],
        with_data: true,
        slot: 4,
    };
    let bytes = cmd.encode().unwrap();
    assert_eq!(bytes.len(), 27);
    assert_eq!(AuthorityCommand::decode(&bytes).unwrap(), cmd);

    let mut bad_flag = bytes.clone();
    bad_flag[25] = 2;
    assert!(AuthorityCommand::decode(&bad_flag).is_err());

    let mut bad_slot = bytes.clone();
    bad_slot[26] = 9;
    assert!(AuthorityCommand::decode(&bad_slot).is_err());

    let mut extra = bytes;
    extra.push(0);
    assert!(AuthorityCommand::decode(&extra).is_err());
}

#[test]
fn survival_spoof_with_data_is_rejected_and_plain_pick_only_swaps() {
    let (mut st, _dir, ticket, player) = rig();
    let reg = st.players.reg.clone();
    let stone = reg.id("stone").unwrap();
    let chest_item = reg.id("chest").unwrap();
    // 目标箱子里装有石头，生存玩家不得复制。
    let mut chest = Chest::new(CHEST_SLOTS, reg.clone());
    chest.set_slot(0, Some(ItemStack::new(stone, 12)));
    let mut cs = ContainersStage::default();
    cs.put([2, 1, 2], Write::Image(chest.keyed()));
    st.chests.commit(cs, 0);

    let mut core = st.players.core(player).unwrap().clone();
    core.mode = Mode::Survival;
    core.survival.inv.set(12, Some(ItemStack::new(stone, 5)));
    core.survival.select(0);
    st.players.state.insert(player.0, core, 0);

    let scope = DimScope::main();
    let spoof = AuthorityCommand::PickBlock {
        pos: [2, 1, 2],
        with_data: true,
        slot: 0,
    };
    let raw = spoof.encode().unwrap();
    assert!(execute_command(
        &mut st,
        &ticket,
        OpId(1),
        &scope,
        &raw,
        &spoof,
        ChunkPos::new(0, 0, 0)
    )
    .is_err());
    assert!(st
        .players
        .core(player)
        .unwrap()
        .active()
        .inv
        .get(0)
        .is_none());

    // 生存普通选取（with_data = false）：背包里有石头则交换到当前格，不会凭空造出箱子。
    let pick_stone = AuthorityCommand::PickBlock {
        pos: [3, 1, 2],
        with_data: false,
        slot: 0,
    };
    let raw_s = pick_stone.encode().unwrap();
    execute_command(
        &mut st,
        &ticket,
        OpId(2),
        &scope,
        &raw_s,
        &pick_stone,
        ChunkPos::new(0, 0, 0),
    )
    .unwrap();
    assert_eq!(
        st.players
            .core(player)
            .unwrap()
            .active()
            .inv
            .get(0)
            .map(|s| (s.item, s.count)),
        Some((stone, 5))
    );
    let pick_missing = AuthorityCommand::PickBlock {
        pos: [2, 1, 2],
        with_data: false,
        slot: 1,
    };
    let raw_m = pick_missing.encode().unwrap();
    execute_command(
        &mut st,
        &ticket,
        OpId(3),
        &scope,
        &raw_m,
        &pick_missing,
        ChunkPos::new(0, 0, 0),
    )
    .unwrap();
    assert_ne!(
        st.players
            .core(player)
            .unwrap()
            .active()
            .inv
            .get(1)
            .map(|s| s.item),
        Some(chest_item)
    );
}

#[test]
fn creative_pick_copies_chest_payload_and_restores_on_place_atomically() {
    let (mut st, _dir, ticket, player) = rig();
    let reg = st.players.reg.clone();
    let stone = reg.id("stone").unwrap();
    let mut chest = Chest::new(CHEST_SLOTS, reg.clone());
    chest.set_slot(3, Some(ItemStack::new(stone, 19)));
    let mut cs = ContainersStage::default();
    cs.put([2, 1, 2], Write::Image(chest.keyed()));
    st.chests.commit(cs, 0);

    let mut core = st.players.core(player).unwrap().clone();
    core.mode = Mode::Creative;
    core.creative = PlayerInv::new();
    core.creative.sync(&reg);
    st.players.state.insert(player.0, core, 0);

    let scope = DimScope::main();
    let pick = AuthorityCommand::PickBlock {
        pos: [2, 1, 2],
        with_data: true,
        slot: 2,
    };
    let raw = pick.encode().unwrap();
    execute_command(
        &mut st,
        &ticket,
        OpId(1),
        &scope,
        &raw,
        &pick,
        ChunkPos::new(0, 0, 0),
    )
    .unwrap();
    let held = st
        .players
        .core(player)
        .unwrap()
        .active()
        .inv
        .get(2)
        .unwrap();
    assert_eq!(held.count, 1);
    assert!(held.data.is_some());

    // 创造模式原样放回新位置 [4, 1, 2]，内容一致。
    let place = AuthorityCommand::PlaceBlock {
        pos: [4, 1, 2],
        block: "base:chest".into(),
    };
    let raw_p = place.encode().unwrap();
    execute_command(
        &mut st,
        &ticket,
        OpId(2),
        &scope,
        &raw_p,
        &place,
        ChunkPos::new(0, 0, 0),
    )
    .unwrap();
    let restored = st.chests.containers.get([4, 1, 2]).unwrap();
    assert_eq!(
        restored.slots()[3].map(|s| (s.item, s.count)),
        Some((stone, 19))
    );

    // 镜像雕刻：授权后 //mset 与 //undo 单步撤销零偏差。
    let run_s = |st: &mut AuthorityState, op, args: &[&str]| {
        let list: Vec<String> = args.iter().map(|s| (*s).to_owned()).collect();
        execute_sculpt(st, player, &ticket, (player, OpId(op), 0, Digest(0)), &list).unwrap();
    };
    let get = |st: &AuthorityState, chunk, pos: [Coord; 3]| {
        let (_, t) = st.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID).unwrap();
        let at = BlockPos::new(pos[0], pos[1], pos[2]).local();
        t.chunks.get(&chunk).unwrap().get(at)
    };
    st.grants.grant_command(player, CommandPerm::Sculpt);
    run_s(&mut st, 10, &["pos1", "2", "2", "2"]);
    run_s(&mut st, 11, &["pos2", "3", "2", "2"]);
    run_s(&mut st, 12, &["mset", "stone", "x", "0"]);
    assert_eq!(
        get(&st, ChunkPos::new(0, 0, 0), [2, 2, 2]),
        mw_world::BlockId(1)
    );
    assert_eq!(
        get(&st, ChunkPos::new(-1, 0, 0), [-2, 2, 2]),
        mw_world::BlockId(1)
    );
    run_s(&mut st, 13, &["undo"]);
    assert_eq!(get(&st, ChunkPos::new(0, 0, 0), [2, 2, 2]), mw_world::AIR);
    assert_eq!(get(&st, ChunkPos::new(-1, 0, 0), [-2, 2, 2]), mw_world::AIR);
}
