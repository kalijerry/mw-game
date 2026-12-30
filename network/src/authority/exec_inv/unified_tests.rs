//! 统一背包与联机权威权限回归测试：
//! 生存摆放物品 -> 无权限切模式/取物被拒 -> 授权切创造位置不变 -> 取物 ->
//! 切回生存物品与位置/数量全保留 -> 写盘重读一致。

use crate::authority::command::AuthorityCommand;
use crate::authority::exec::execute_command;
use crate::authority::exec_srv::execute_server_command;
use crate::authority::grants::{hash_ticket, CommandPerm};
use crate::authority::inv_query::snapshot;
use crate::authority::srv_cmd::ServerCommand;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::TerrainModule;
use crate::dimension::DimScope;
use mw_items::ItemStack;
use mw_mod_player::Mode;
use mw_player_store::{decode_inv, LocalPlayers, PlayerStore};
use mw_runtime::{ModuleSet, WorldConfig};
use mw_save::DirStore;
use mw_session::{OpId, PlayerId};
use mw_world::{Chunk, ChunkPos, NameTable};
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

fn rig() -> (AuthorityState, tempfile::TempDir, [u8; 32], PlayerId) {
    let names = NameTable::from_names(vec!["base:air".into(), "base:stone".into()]);
    let mut chunks = BTreeMap::new();
    chunks.insert(ChunkPos::new(0, 0, 0), Chunk::default());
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
    let player = PlayerId(11);
    let ticket = [0x42u8; 32];
    st.grants
        .grant(hash_ticket(&ticket), player, 1, ChunkPos::new(0, 0, 0))
        .unwrap();
    st.players.admit(player, None, [2.5, 0.0, 2.5], 0);
    st.life.diets.admit(player.0);
    st.ensure_player(player, &ticket, 0).unwrap();
    (st, dir, ticket, player)
}

#[test]
fn unified_inventory_mode_switch_permissions_and_persistence() {
    let (mut st, dir, ticket, player) = rig();
    let reg = st.players.reg.clone();
    let stone = reg.id("stone").unwrap();
    let dirt = reg.id("dirt").unwrap();
    let scope = DimScope::main();

    // 1. 生存模式放置物品到快捷栏、主背包、副手并选定快捷栏 2。
    let mut core = st.players.core(player).unwrap().clone();
    core.mode = Mode::Survival;
    core.inv.inv.set(2, Some(ItemStack::new(stone, 7)));
    core.inv.inv.set(14, Some(ItemStack::new(dirt, 11)));
    core.inv.off.set(0, Some(ItemStack::new(stone, 3)));
    core.inv.select(2);
    st.players.state.insert(player.0, core, 0);
    let before = st.players.core(player).unwrap().inv.clone();

    // 2. 无创造权限的玩家尝试切模式或发取物请求，全部被服务端拒绝且背包不变。
    let gm_creative = ServerCommand::parse("/gamemode creative").unwrap();
    assert!(execute_server_command(
        &mut st,
        &ticket,
        OpId(1),
        "/gamemode creative",
        &gm_creative
    )
    .is_err());
    assert_eq!(st.players.core(player).unwrap().mode, Mode::Survival);
    for (op_id, btn) in [(10u64, 0u8), (11, 1), (12, 2), (13, 3), (14, 4)] {
        let cmd = AuthorityCommand::Palette {
            item: dirt.0,
            button: btn,
        };
        let raw = cmd.encode().unwrap();
        assert!(execute_command(
            &mut st,
            &ticket,
            OpId(op_id),
            &scope,
            &raw,
            &cmd,
            ChunkPos::new(0, 0, 0)
        )
        .is_err());
    }
    let pick_spoof = AuthorityCommand::PickBlock {
        pos: [2, 1, 2],
        with_data: true,
        slot: 0,
    };
    let raw_pick = pick_spoof.encode().unwrap();
    assert!(execute_command(
        &mut st,
        &ticket,
        OpId(15),
        &scope,
        &raw_pick,
        &pick_spoof,
        ChunkPos::new(0, 0, 0)
    )
    .is_err());
    assert_eq!(st.players.core(player).unwrap().inv, before);

    // 3. 授予创造权限后切创造：位置与数量不变，快照编码也一致。
    st.grants.grant_commands(player, [CommandPerm::Creative]);
    execute_server_command(
        &mut st,
        &ticket,
        OpId(2),
        "/gamemode creative",
        &gm_creative,
    )
    .unwrap();
    assert_eq!(st.players.core(player).unwrap().mode, Mode::Creative);
    let snap_c = snapshot(&st, player).unwrap();
    assert!(snap_c.creative);
    assert_eq!(decode_inv(&reg, &snap_c.data).unwrap(), before);

    // 4. 在创造取物页取一组 dirt 放进背包，再用 FILL + TRASH 清光标。
    let give = AuthorityCommand::Palette {
        item: dirt.0,
        button: 2,
    };
    let raw_give = give.encode().unwrap();
    execute_command(
        &mut st,
        &ticket,
        OpId(20),
        &scope,
        &raw_give,
        &give,
        ChunkPos::new(0, 0, 0),
    )
    .unwrap();
    let fill = AuthorityCommand::Palette {
        item: stone.0,
        button: 4,
    };
    let raw_fill = fill.encode().unwrap();
    execute_command(
        &mut st,
        &ticket,
        OpId(21),
        &scope,
        &raw_fill,
        &fill,
        ChunkPos::new(0, 0, 0),
    )
    .unwrap();
    let trash = AuthorityCommand::Palette { item: 0, button: 3 };
    let raw_trash = trash.encode().unwrap();
    execute_command(
        &mut st,
        &ticket,
        OpId(22),
        &scope,
        &raw_trash,
        &trash,
        ChunkPos::new(0, 0, 0),
    )
    .unwrap();

    // 5. 切回生存：所有原物品位置/数量不变，创造取的 dirt 也在，再次拒绝取物。
    let gm_survival = ServerCommand::parse("/gamemode survival").unwrap();
    execute_server_command(
        &mut st,
        &ticket,
        OpId(3),
        "/gamemode survival",
        &gm_survival,
    )
    .unwrap();
    let after = st.players.core(player).unwrap().clone();
    assert_eq!(after.mode, Mode::Survival);
    assert_eq!(after.inv.inv.get(2), Some(ItemStack::new(stone, 7)));
    assert_eq!(after.inv.off.get(0), Some(ItemStack::new(stone, 3)));
    assert_eq!(after.inv.selected, 2);
    assert!(after.inv.cursor.0.is_none());
    assert_eq!(after.inv.inv.count(dirt), 11 + reg.max_stack(dirt));
    assert!(execute_command(
        &mut st,
        &ticket,
        OpId(23),
        &scope,
        &raw_give,
        &give,
        ChunkPos::new(0, 0, 0)
    )
    .is_err());

    // 6. 落盘并重载（mw-player-store v8）：完整状态一致。
    let dirty = st.players.dirty().unwrap();
    let saved = dirty
        .into_iter()
        .find(|(s, _)| s.player == player)
        .unwrap()
        .0;
    let world_dir = dir.path().join("world");
    std::fs::create_dir_all(&world_dir).unwrap();
    let blocks = mw_world::Registry::new();
    let mut store =
        mw_save::DirStore::create(&world_dir, &blocks, mw_save::WorldMeta::default()).unwrap();
    let base = store.generation().unwrap();
    store.begin_batch();
    LocalPlayers::open(&mut store, &reg)
        .unwrap()
        .stage(base, std::slice::from_ref(&saved))
        .unwrap();
    mw_save::ChunkStore::flush(&mut store).unwrap();
    drop(store);
    let mut reopen = DirStore::open_readonly(&world_dir, &blocks).unwrap();
    let loaded = LocalPlayers::open(&mut reopen, &reg)
        .unwrap()
        .load(player)
        .unwrap()
        .unwrap();
    assert_eq!(loaded.mode, mw_player_store::Mode::Survival);
    assert_eq!(loaded.inv, after.inv);
}
