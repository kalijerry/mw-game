//! 权威制图域测试：开图、共享复制分身动态更新、制图台放大/锁定、旗帜地标、磁石绑定、死亡记录与重启持久化。

use super::{apply, plan_use, CartographyHost};
use crate::authority::act_terrain::LocalTerrain;
use crate::authority::act_views::DropsSnap;
use crate::authority::players::Players;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::TerrainModule;
use mw_actions::base::BaseViews;
use mw_items::{ItemRegistry, RecipeRegistry};
use mw_map::{decode_map_id, decode_pos, COMPASS_DIM_KEY, COMPASS_POS_KEY, MAP_ID_KEY};
use mw_mod_player::Op;
use mw_runtime::action::ResKey;
use mw_runtime::{ModuleSet, WorldConfig};
use mw_sandbox::cartography::{BANNERS, CARTOGRAPHY_TABLE, DISPLAY_FRAME, LODESTONE};
use mw_session::PlayerId;
use mw_world::{BlockId, BlockPos, Chunk, ChunkPos, LocalPos, NameTable};
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

fn test_state() -> AuthorityState {
    let names = NameTable::from_names(vec![
        "base:air".into(),
        "base:grass".into(),
        CARTOGRAPHY_TABLE.into(),
        LODESTONE.into(),
        DISPLAY_FRAME.into(),
        BANNERS[2].0.into(),
        "base:water".into(),
    ]);
    let mut chunk = Chunk::default();
    chunk.set(LocalPos::new(1, 0, 1), BlockId(2)); // cartography table
    chunk.set(LocalPos::new(2, 0, 1), BlockId(3)); // lodestone
    chunk.set(LocalPos::new(2, 0, 0), BlockId(4)); // display frame (unobstructed LOS)
    chunk.set(LocalPos::new(0, 0, 2), BlockId(5)); // red banner (unobstructed LOS)
    chunk.set(LocalPos::new(0, 0, 0), BlockId(1)); // grass
    let chunks = BTreeMap::from([(ChunkPos::new(0, 0, 0), chunk)]);
    let mut set = ModuleSet::new();
    set.add(TerrainModule::new(names.clone(), chunks));
    let world = set.build(WorldConfig::default()).unwrap();
    let mut st = AuthorityState::for_test(
        world,
        Arc::new(names),
        Arc::new(NameTable::from_names(vec![])),
        Arc::new(RwLock::new(BTreeMap::new())),
        BTreeMap::new(),
    );
    let reg = ItemRegistry::from_json(
        r#"{"items":[
            {"key":"empty_map","name":"空白地图","category":"other","max_stack":64},
            {"key":"filled_map","name":"地图","category":"other","max_stack":64},
            {"key":"paper","name":"纸张","category":"material","max_stack":64},
            {"key":"glass_pane","name":"玻璃板","category":"block","max_stack":64},
            {"key":"compass","name":"指南针","category":"tool","max_stack":1}
        ]}"#,
    )
    .unwrap();
    st.players = Players::new(Arc::new(reg), Arc::new(RecipeRegistry::default()));
    st
}

fn give(st: &mut AuthorityState, player: PlayerId, key: &str, count: u32) {
    let stage = st
        .players
        .plan_all(
            player,
            vec![Op::Give {
                key: ResKey::plain(key),
                count,
            }],
        )
        .unwrap();
    st.players.commit_player(player, stage, 0);
}

#[test]
fn clone_shares_live_sheet_and_persists_with_death_pos_and_banners() {
    let mut st = test_state();
    let p = PlayerId(1);
    let ticket = [9u8; 32];
    st.server.spawn = Some([0, 1, 0]);
    st.grants
        .grant(
            crate::authority::grants::hash_ticket(&ticket),
            p,
            1,
            ChunkPos::new(0, 0, 0),
        )
        .unwrap();
    let scope = crate::dimension::DimScope::main();
    let joined = st
        .update_presence(&ticket, &scope, Default::default())
        .unwrap();
    st.update_presence(
        &ticket,
        &scope,
        crate::authority::PlayerMove {
            lease: joined.lease,
            sequence: 1,
            pose: Some(joined.pose),
        },
    )
    .unwrap();
    st.admit_player(p, None, [0.5, 1.0, 0.5], 0);
    give(&mut st, p, "empty_map", 1);
    give(&mut st, p, "paper", 1);
    give(&mut st, p, "glass_pane", 1);

    // 激活空白地图得到编号地图。
    apply(&mut st, p, "activate", "", 1).unwrap();
    let held = st.players.core(p).unwrap().active().held().unwrap();
    let map_id = decode_map_id(&st.players.registry().entry(held, MAP_ID_KEY).unwrap()).unwrap();
    assert!(st.tools.cartography.sheet(map_id).unwrap().explored_count() > 0);

    // 再给一张空白地图并复制分身：背包中应有 2 张共享同一编号的地图。
    give(&mut st, p, "empty_map", 1);
    apply(&mut st, p, "clone", "1 0 1", 2).unwrap();
    let held_after = st.players.core(p).unwrap().active().held().unwrap();
    assert_eq!(held_after.count, 2);
    let cloned_id =
        decode_map_id(&st.players.registry().entry(held_after, MAP_ID_KEY).unwrap()).unwrap();
    assert_eq!(cloned_id, map_id);

    // 右键旗帜添加红色地标，共享地图版本号递增。
    let rev_before = st.tools.cartography.sheet(map_id).unwrap().version;
    let snap = st.players.snap_pose(p, st.player_pose(p));
    let terrain = LocalTerrain::empty(&st.catalog.block_table);
    let drops = DropsSnap::new(None, 0);
    let chests = st.chests.snap_at(&[], 0);
    let rules = st.place_rules();
    let views = BaseViews {
        player: &snap,
        terrain: &terrain,
        containers: &chests,
        drops: &drops,
        gate: &rules.as_ref(),
    };
    assert!(plan_use(&mut st, &views, p, [0, 0, 2]).unwrap().is_some());
    assert!(st.tools.cartography.sheet(map_id).unwrap().version > rev_before);
    assert_eq!(st.tools.cartography.sheet(map_id).unwrap().banners.len(), 1);

    // 放大得到新编号（1:2），且原地图仍保留 1 张。
    apply(&mut st, p, "scale", "1 0 1", 3).unwrap();
    let core = st.players.core(p).unwrap();
    let reg = st.players.registry();
    let scaled_id = (0..core.active().inv.len())
        .filter_map(|i| core.active().inv.get(i))
        .filter_map(|s| reg.entry(s, MAP_ID_KEY).and_then(|b| decode_map_id(&b)))
        .find(|&id| id != map_id)
        .unwrap();
    assert_eq!(st.tools.cartography.sheet(scaled_id).unwrap().scale, 1);

    // 锁定剩余原图并记录死亡坐标，验证 rev 仅随日志推进且序列化重放无损恢复。
    apply(&mut st, p, "lock", "1 0 1", 4).unwrap();
    let held_locked = st.players.core(p).unwrap().active().held().unwrap();
    let locked_id = decode_map_id(
        &st.players
            .registry()
            .entry(held_locked, MAP_ID_KEY)
            .unwrap(),
    )
    .unwrap();
    assert!(st.tools.cartography.sheet(locked_id).unwrap().locked);
    let rev_after_lock = st.tools.cartography.rev;
    // 对已锁定地图右键旗帜不得修改地标也不得推进 rev。
    {
        let snap = st.players.snap_pose(p, st.player_pose(p));
        let terrain = LocalTerrain::empty(&st.catalog.block_table);
        let drops = DropsSnap::new(None, 0);
        let chests = st.chests.snap_at(&[], 0);
        let rules = st.place_rules();
        let views = BaseViews {
            player: &snap,
            terrain: &terrain,
            containers: &chests,
            drops: &drops,
            gate: &rules.as_ref(),
        };
        assert!(plan_use(&mut st, &views, p, [0, 0, 2]).unwrap().is_some());
    }
    assert_eq!(st.tools.cartography.rev, rev_after_lock);
    assert_eq!(
        st.tools.cartography.sheet(locked_id).unwrap().banners.len(),
        1
    );
    // 探索与死亡记录只置 dirty，不推进参与 handoff_rev 校验的 rev。
    apply(&mut st, p, "explore", "", 5).unwrap();
    st.tools
        .cartography
        .record_death(p.0, "base:overworld", [1_000_000_005.5, 64.0, -99.2]);
    assert_eq!(st.tools.cartography.rev, rev_after_lock);
    assert!(st.tools.cartography.dirty);

    let bytes = st.tools.cartography.encode(st.tools.cartography.rev);
    let mut restored = CartographyHost::default();
    restored.load(&bytes).unwrap();
    assert_eq!(
        restored.last_death(p.0),
        Some(("base:overworld", [1_000_000_005, 64, -100]))
    );
    assert!(restored.sheet(locked_id).unwrap().locked);
    assert_eq!(restored.sheet(map_id).unwrap().banners.len(), 1);
    let _ = BlockPos::new(0, 0, 0);
}

#[test]
fn lodestone_binds_compass_and_display_frame_checks_reach() {
    let mut st = test_state();
    let p = PlayerId(2);
    let ticket = [2u8; 32];
    st.server.spawn = Some([0, 1, 0]);
    st.grants
        .grant(
            crate::authority::grants::hash_ticket(&ticket),
            p,
            1,
            ChunkPos::new(0, 0, 0),
        )
        .unwrap();
    let scope = crate::dimension::DimScope::main();
    let joined = st
        .update_presence(&ticket, &scope, Default::default())
        .unwrap();
    st.update_presence(
        &ticket,
        &scope,
        crate::authority::PlayerMove {
            lease: joined.lease,
            sequence: 1,
            pose: Some(joined.pose),
        },
    )
    .unwrap();
    st.admit_player(p, None, [0.5, 1.0, 0.5], 0);
    give(&mut st, p, "compass", 1);
    let snap = st.players.snap_pose(p, st.player_pose(p));
    let terrain = LocalTerrain::empty(&st.catalog.block_table);
    let drops = DropsSnap::new(None, 0);
    let chests = st.chests.snap_at(&[], 0);
    let rules = st.place_rules();
    let views = BaseViews {
        player: &snap,
        terrain: &terrain,
        containers: &chests,
        drops: &drops,
        gate: &rules.as_ref(),
    };
    assert!(plan_use(&mut st, &views, p, [2, 0, 1]).unwrap().is_some());
    assert!(plan_use(&mut st, &views, p, [100, 0, 100])
        .unwrap()
        .is_none());
    let bound = st.players.core(p).unwrap().active().held().unwrap();
    let reg = st.players.registry();
    assert_eq!(
        reg.entry(bound, COMPASS_DIM_KEY).unwrap(),
        b"base:overworld"
    );
    assert_eq!(
        decode_pos(&reg.entry(bound, COMPASS_POS_KEY).unwrap()),
        Some([2, 0, 1])
    );
    // 非实心展示框也可在无遮挡触及距离内右键挂物。
    let snap = st.players.snap_pose(p, st.player_pose(p));
    let terrain = LocalTerrain::empty(&st.catalog.block_table);
    let drops = DropsSnap::new(None, 0);
    let chests = st.chests.snap_at(&[], 0);
    let rules = st.place_rules();
    let views = BaseViews {
        player: &snap,
        terrain: &terrain,
        containers: &chests,
        drops: &drops,
        gate: &rules.as_ref(),
    };
    assert!(plan_use(&mut st, &views, p, [2, 0, 0]).unwrap().is_some());
    assert!(st.tools.cartography.walls.get([2, 0, 0]).is_some());
}
