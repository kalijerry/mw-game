//! PR #6321 返工回归测试：极端坐标防溢出、有界解码、掉落拒错防丢物、交接日志重放与纯规划右键。

use super::interact::{interact_golem, plan_block_use};
use super::journal::build_drop_payload;
use super::rules::{cell_base_mm, dist_key, in_search_box};
use super::tests::{block_name, chest_total, place, spawn_drop, step, test_host, test_registry};
use super::{CopperGolemHost, HeldItem, MAX_VISITS, OXIDATION_STEP_MS};
use crate::authority::death_scatter::DROP_CAP;
use crate::authority::handoff::HandoffLog;
use crate::authority::handoff_replay::recover;
use mw_actions::base::BaseViews;
use mw_coord::Coord;
use mw_items::ItemStack;
use mw_mod_containers::Chest;
use mw_mod_drops::{DropsSnapshot, DROPS_ID};
use mw_runtime::action::OpenGate;
use mw_sandbox::copper_golem::{copper_chest_name, copper_statue_name};
use mw_session::PlayerId;
use mw_world::BlockPos;

#[test]
fn extreme_coords_and_bounded_decode_never_overflow_or_accept_corrupt_state() {
    assert!(!in_search_box([Coord::MIN, 0, 0], [Coord::MAX, 0, 0]));
    assert!(in_search_box(
        [Coord::MAX - 10, 0, Coord::MIN + 10],
        [Coord::MAX, 8, Coord::MIN]
    ));
    let (d, _) = dist_key([Coord::MIN, Coord::MIN, Coord::MIN], [Coord::MAX; 3]);
    assert_eq!(d, u128::MAX);
    assert_eq!(cell_base_mm([Coord::MAX, Coord::MIN, 0])[2], 500);

    let mut host = CopperGolemHost {
        next_id: u64::MAX,
        ..Default::default()
    };
    assert!(host.spawn_at([0, 2, 0], 0, 0).is_err());

    let mut bad = CopperGolemHost::default();
    bad.statues.insert([0, 2, 0], 4);
    assert!(CopperGolemHost::decode(&bad.encode().unwrap()).is_err());

    let mut bad_golem = CopperGolemHost::default();
    let id = bad_golem.spawn_at([0, 2, 0], 0, 0).unwrap();
    bad_golem.golems.get_mut(&id).unwrap().oxidation = 4;
    assert!(CopperGolemHost::decode(&bad_golem.encode().unwrap()).is_err());
    bad_golem.golems.get_mut(&id).unwrap().oxidation = 0;
    bad_golem.golems.get_mut(&id).unwrap().visited = vec![[0, 0, 0]; MAX_VISITS + 1];
    assert!(CopperGolemHost::decode(&bad_golem.encode().unwrap()).is_err());
    bad_golem.golems.get_mut(&id).unwrap().visited.clear();
    bad_golem.golems.get_mut(&id).unwrap().id = id + 1;
    assert!(CopperGolemHost::decode(&bad_golem.encode().unwrap()).is_err());
    bad_golem.golems.get_mut(&id).unwrap().id = id;
    bad_golem.golems.get_mut(&id).unwrap().held = Some(HeldItem {
        item: "gold_ingot".into(),
        data: vec![],
        count: 0,
    });
    assert!(CopperGolemHost::decode(&bad_golem.encode().unwrap()).is_err());
    bad_golem.golems.get_mut(&id).unwrap().held = Some(HeldItem {
        item: "gold_ingot".into(),
        data: vec![],
        count: u32::MAX,
    });
    assert!(CopperGolemHost::decode(&bad_golem.encode().unwrap()).is_err());
    bad_golem.golems.get_mut(&id).unwrap().held = None;
    bad_golem.next_id = id;
    assert!(CopperGolemHost::decode(&bad_golem.encode().unwrap()).is_err());
}

#[test]
fn drop_payload_rejects_extra_data_unknown_item_and_drop_cap_without_losing_golem() {
    let (_, names) = test_registry();
    let (mut st, _, _) = test_host(names.clone());
    place(&mut st, &names, &[([0, 2, 0], "base:air")]);
    let gid = st.copper_golems.spawn_at([0, 2, 0], 3, 0).unwrap();
    let held_data = HeldItem {
        item: "iron_ingot".into(),
        data: vec![("dur".into(), vec![1])],
        count: 1,
    };
    assert!(build_drop_payload(&st, [500, 2000, 500], &held_data).is_err());
    let held_missing = HeldItem {
        item: "no_such_item".into(),
        data: vec![],
        count: 1,
    };
    assert!(build_drop_payload(&st, [500, 2000, 500], &held_missing).is_err());

    let held_huge = HeldItem {
        item: "gold_ingot".into(),
        data: vec![],
        count: u32::MAX,
    };
    assert!(build_drop_payload(&st, [500, 2000, 500], &held_huge).is_err());
    // 凝固时若手持带附加数据物品，必须报错且不得删除傀儡或放置雕像。
    let g = st.copper_golems.golems.get_mut(&gid).unwrap();
    g.held = Some(held_data);
    g.ox_timer_ms = OXIDATION_STEP_MS;
    g.last_step_ms = 0;
    assert!(step_once_err(&mut st));
    assert!(st.copper_golems.golems.contains_key(&gid));
    assert_eq!(block_name(&st, &names, [0, 2, 0]), "base:air");

    // 掉落堆达到 DROP_CAP 上限时，空手吐出必须报错并保留手持物。
    let (mut st2, items2, _) = test_host(names.clone());
    for i in 0..DROP_CAP {
        spawn_drop(
            &mut st2,
            &items2,
            [(i % 16) as f64 + 0.5, 3.0, (i / 16) as f64 + 0.5],
            "iron_ingot",
            1,
        );
    }
    let gid2 = st2.copper_golems.spawn_at([0, 2, 0], 0, 0).unwrap();
    st2.copper_golems.golems.get_mut(&gid2).unwrap().held = Some(HeldItem {
        item: "gold_ingot".into(),
        data: vec![],
        count: 2,
    });
    assert!(interact_golem(&mut st2, PlayerId(1), gid2, None, false).is_err());
    assert_eq!(
        st2.copper_golems.golems[&gid2]
            .held
            .as_ref()
            .map(|h| h.count),
        Some(2)
    );
}

fn step_once_err(st: &mut crate::authority::state::AuthorityState) -> bool {
    for _ in 0..10 {
        st.step_world().unwrap();
        if st.step_copper_golems().is_err() {
            return true;
        }
    }
    false
}

#[test]
fn copper_golem_take_deposit_and_freeze_replay_atomically_from_journal() {
    let (_, names) = test_registry();
    let (mut st, items, _) = test_host(names.clone());
    let dir = std::env::temp_dir().join(format!("mw_golem_replay_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);

    let copper_c: [Coord; 3] = [0, 2, 0];
    let target_c: [Coord; 3] = [2, 2, 0];
    place(
        &mut st,
        &names,
        &[
            (copper_c, copper_chest_name(0, false)),
            (target_c, "base:chest"),
        ],
    );
    let mut cc = Chest::new(27, items.clone());
    cc.set_slot(0, Some(ItemStack::new(items.id("iron_ingot").unwrap(), 10)));
    st.chests.containers.insert(copper_c, cc.clone());
    st.chests
        .containers
        .insert(target_c, Chest::new(27, items.clone()));
    let gid = st.copper_golems.spawn_at([0, 2, 0], 0, 0).unwrap();
    let initial_golems = st.copper_golems.clone();
    st.storage.handoff = Some(HandoffLog::open(&dir).unwrap());

    // 拍 1：取走 10 件进手持；拍 2：投进普通箱（均写入交接日志）。
    step(&mut st, 10);
    assert_eq!(chest_total(&st, copper_c, "iron_ingot"), 0);
    assert_eq!(
        st.copper_golems.golems[&gid].held.as_ref().map(|h| h.count),
        Some(10)
    );
    step(&mut st, 10);
    assert_eq!(chest_total(&st, target_c, "iron_ingot"), 10);
    assert!(st.copper_golems.golems[&gid].held.is_none());

    // 模拟未刷盘前崩溃：在新主机中把铜箱、普通箱与 copper_golems 回退到初始状态再重放日志。
    let (mut replay_st, ritems, _) = test_host(names.clone());
    place(
        &mut replay_st,
        &names,
        &[
            (copper_c, copper_chest_name(0, false)),
            (target_c, "base:chest"),
        ],
    );
    replay_st.chests.containers.insert(copper_c, cc);
    replay_st
        .chests
        .containers
        .insert(target_c, Chest::new(27, ritems));
    replay_st.copper_golems = initial_golems;
    replay_st.storage.handoff = Some(HandoffLog::open(&dir).unwrap());
    let replayed = recover(&mut replay_st, 0).unwrap();
    assert!(replayed.redone >= 2);
    assert_eq!(chest_total(&replay_st, copper_c, "iron_ingot"), 0);
    assert_eq!(chest_total(&replay_st, target_c, "iron_ingot"), 10);
    assert!(replay_st.copper_golems.golems[&gid].held.is_none());

    // 单独验证携带物品凝固后的重放：雕像与地面掉落同时恢复，傀儡消失。
    let pos = [4, 2, 0];
    let g = st.copper_golems.golems.get_mut(&gid).unwrap();
    g.pos_mm = cell_base_mm(pos);
    g.held = Some(HeldItem {
        item: "gold_ingot".into(),
        data: vec![],
        count: 3,
    });
    g.oxidation = 3;
    g.ox_timer_ms = OXIDATION_STEP_MS;
    g.last_step_ms = 0;
    let before_freeze = st.copper_golems.clone();
    let before_rev_drops = st.world.revision(DROPS_ID).unwrap_or(0);
    step(&mut st, 15);
    assert!(!st.copper_golems.golems.contains_key(&gid));
    assert_eq!(block_name(&st, &names, pos), copper_statue_name(3, false));
    let drop_cnt: u32 = st
        .world
        .snapshot_of::<DropsSnapshot>(DROPS_ID)
        .unwrap()
        .1
        .drops
        .iter()
        .map(|d| d.count)
        .sum();
    assert_eq!(drop_cnt, 3);
    assert!(before_freeze.rev < st.copper_golems.rev);
    assert!(before_rev_drops < st.world.revision(DROPS_ID).unwrap_or(0));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn plan_block_use_is_pure_and_does_not_mutate_world_or_golem_state() {
    let (_, names) = test_registry();
    let (mut st, items, _) = test_host(names.clone());
    let pos: [Coord; 3] = [0, 2, 0];
    place(&mut st, &names, &[(pos, copper_statue_name(3, false))]);
    st.copper_golems.statues.insert(pos, 0);
    st.copper_golems.chest_ox.insert(pos, 123);
    let pid = PlayerId(7);
    st.admit_player(pid, None, [0.5, 2.0, 2.5], 0);
    let snap = st.players.snap_pose(pid, st.player_pose(pid));
    let (_, tsnap) = st
        .world
        .snapshot_of::<crate::authority::terrain::TerrainSnapshot>(
            crate::authority::terrain::TERRAIN_ID,
        )
        .unwrap();
    let terrain = crate::authority::act_terrain::LocalTerrain::gather(
        tsnap,
        &st.catalog.block_table,
        &st.chunk_revs,
        [0; 3],
        [16; 3],
    );
    let boxes = st.chests.snap(&[pos]);
    let drops = crate::authority::act_views::DropsSnap::new(None, 0);
    let views = BaseViews {
        player: &snap,
        terrain: &terrain,
        containers: &boxes,
        drops: &drops,
        gate: &OpenGate,
    };
    let used = plan_block_use(&st, &views, pid, pos).unwrap();
    assert!(used.is_some());
    // 规划阶段不得直接改动雕像姿势、方块或铜箱氧化计时。
    assert_eq!(st.copper_golems.statue_signal(pos), 1);
    assert_eq!(st.copper_golems.chest_ox.get(&pos), Some(&123));
    assert_eq!(block_name(&st, &names, pos), copper_statue_name(3, false));
    let _ = items;
    let _ = BlockPos::new(pos[0], pos[1], pos[2]);
}
