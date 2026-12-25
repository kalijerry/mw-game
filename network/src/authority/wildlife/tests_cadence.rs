//! 远处野生生物降频调度的频率无关性、近远切换与模拟距离冻结测试。

use super::cadence::{BASE_STEP_MS, FAR_STEP_MS, FAR_STRIDE};
use super::Wildlife;
use crate::authority::husbandry::{HusbandryServer, FENCE};
use crate::authority::state::AuthorityState;
use crate::authority::TerrainModule;
use mw_mod_husbandry::host::{actor_specs, FLEECE_ITEM};
use mw_runtime::{MemoryStore, ModuleSet, PackPlan, WorldConfig};
use mw_world::{BlockId, Chunk, ChunkPos, Coord, LocalPos, NameTable};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

fn rig() -> AuthorityState {
    let mut chunks = BTreeMap::new();
    let mut floor = Chunk::default();
    for x in 0..16 {
        for z in 0..16 {
            floor.set(LocalPos::new(x, 4, z), BlockId(1));
        }
    }
    let fence_id = BlockId(2);
    for cx in -1..=8 {
        for cz in -1..=1 {
            let mut chunk = floor.clone();
            if cx == 0 && cz == 0 {
                chunk.set(LocalPos::new(3, 5, 5), fence_id);
                chunk.set(LocalPos::new(12, 4, 5), BlockId(0));
            }
            chunks.insert(ChunkPos::new(cx, 0, cz), chunk);
        }
    }
    let loaded: BTreeSet<_> = chunks.keys().copied().collect();
    let names = Arc::new(NameTable::from_names(vec![
        "base:air".into(),
        "base:stone".into(),
        FENCE.into(),
        mw_mod_husbandry::host::TROUGH_BLOCK.into(),
    ]));
    let mut set = ModuleSet::new();
    set.add(TerrainModule::new((*names).clone(), chunks));
    let world = set
        .build(WorldConfig {
            seed: 19,
            tick_ms: 50,
            ..Default::default()
        })
        .unwrap();
    let mut st = AuthorityState::for_test(
        world,
        names.clone(),
        names.clone(),
        Default::default(),
        Default::default(),
    );
    let mut store = MemoryStore::default();
    let kinds = actor_specs();
    st.wildlife =
        Wildlife::open_with(&mut store, 19, 0, &loaded, Default::default(), &kinds).unwrap();
    let ordered: Vec<_> = mw_packs::builtin()
        .manifests()
        .into_iter()
        .filter(|m| m.id == mw_mod_husbandry::MANIFEST.id)
        .collect();
    let mut catalog = mw_items::Catalog::default();
    mw_sandbox::append_items(&mut catalog).unwrap();
    use mw_mod_husbandry::host::{ITEMS_JSON, RECIPES_JSON};
    catalog.append(ITEMS_JSON, RECIPES_JSON).unwrap();
    if !catalog.has_item(FLEECE_ITEM) {
        catalog
            .append(
                mw_mod_husbandry::host::FLEECE_ITEM_JSON,
                r#"{"recipes":[]}"#,
            )
            .unwrap();
    }
    let items = catalog.build().unwrap().0;
    st.husbandry = HusbandryServer::open(
        &PackPlan { ordered },
        &mut store,
        &items,
        names.names(),
        19,
        0,
    )
    .unwrap();
    assert!(st.husbandry.is_some(), "畜牧宿主应已启用");
    st.set_forced_sim_chunks(loaded);
    st
}

fn spawn_mix(st: &mut AuthorityState) -> Vec<u64> {
    let kinds = actor_specs();
    let positions: [[Coord; 3]; 6] = [
        [2_500, 5_000, 5_500],
        [4_500, 12_000, 5_500],
        [100_000, 5_000, 5_500],
        [102_000, 5_000, 5_500],
        [104_000, 5_000, 5_500],
        [106_000, 11_000, 5_500],
    ];
    positions
        .into_iter()
        .enumerate()
        .map(|(i, pos)| {
            st.wildlife
                .spawn_kind(kinds[i % kinds.len()].0, pos)
                .unwrap()
        })
        .collect()
}

#[test]
fn cadence_schedules_produce_bit_identical_actor_state() {
    let schedules: [Vec<u64>; 4] = [
        vec![50; 40],
        vec![100; 20],
        vec![25; 80],
        vec![150, 50, 250, 300, 450, 800],
    ];
    let people = [[0, 5_000, 0]];
    let mut results = Vec::new();
    for steps in &schedules {
        assert_eq!(steps.iter().sum::<u64>(), 2_000);
        let mut st = rig();
        let ids = spawn_mix(&mut st);
        let mut cursor = 0_u64;
        for &dt in steps {
            let next = cursor + dt;
            st.step_falls_span_with_people(cursor, next, &people)
                .unwrap();
            cursor = next;
        }
        let ledger = st.wildlife.actor_ledger_for_test();
        let air_near = ledger.0.iter().find(|r| r.0 == ids[1]).unwrap();
        let air_far = ledger.0.iter().find(|r| r.0 == ids[5]).unwrap();
        assert!(air_near.2[1] < 12_000, "近处悬空生物应下落");
        assert!(air_far.2[1] < 11_000, "远处悬空生物应下落");
        results.push(ledger);
    }
    for (i, got) in results.iter().enumerate().skip(1) {
        assert_eq!(got, &results[0], "推进切分方案 {i} 与 40×50ms 结果不一致");
    }
}

#[test]
fn far_actors_update_every_200ms_and_switch_smoothly_when_player_approaches_or_leaves() {
    let mut st = rig();
    let ids = spawn_mix(&mut st);
    let far_ids = &ids[2..5];
    let far_people = [[0, 5_000, 0]];
    let mut cursor = 0;
    for _ in 0..5 {
        let next = cursor + BASE_STEP_MS;
        st.step_falls_span_with_people(cursor, next, &far_people)
            .unwrap();
        cursor = next;
        assert_eq!(st.wildlife.cadence.last_ms(ids[0], 0), cursor);
        for &id in far_ids {
            let phase = (id % FAR_STRIDE) * BASE_STEP_MS;
            let got = st.wildlife.cadence.last_ms(id, 0);
            if cursor % FAR_STEP_MS == phase {
                assert_eq!(got, cursor, "远处生物 {id} 应在相位 {phase} 唤醒");
            } else {
                assert_ne!(got, cursor, "远处生物 {id} 不应在非相位时刻 {cursor} 唤醒");
            }
        }
    }
    // 玩家靠近后，处于滞后状态的远处生物立即补齐并切换到 50ms 节奏。
    let target = far_ids
        .iter()
        .copied()
        .find(|&id| st.wildlife.cadence.last_ms(id, 0) < cursor)
        .expect("应存在未刚唤醒的远处生物");
    let near_target = [[102_000, 5_000, 5_500]];
    let next = cursor + BASE_STEP_MS;
    st.step_falls_span_with_people(cursor, next, &near_target)
        .unwrap();
    cursor = next;
    assert_eq!(st.wildlife.cadence.last_ms(target, 0), cursor);
    let next = cursor + BASE_STEP_MS;
    st.step_falls_span_with_people(cursor, next, &near_target)
        .unwrap();
    cursor = next;
    assert_eq!(st.wildlife.cadence.last_ms(target, 0), cursor);

    // 玩家离开后，恢复为仅在自身 FAR_STEP_MS 相位槽唤醒。
    let mut skipped_once = false;
    for _ in 0..4 {
        let next = cursor + BASE_STEP_MS;
        st.step_falls_span_with_people(cursor, next, &far_people)
            .unwrap();
        cursor = next;
        let phase = (target % FAR_STRIDE) * BASE_STEP_MS;
        if cursor % FAR_STEP_MS != phase {
            assert_ne!(st.wildlife.cadence.last_ms(target, 0), cursor);
            skipped_once = true;
        }
    }
    assert!(skipped_once, "离开后应至少跳过一次非相位 tick");
}

#[test]
fn sim_range_frozen_actors_do_not_catch_up_frozen_time() {
    let mut st = rig();
    let kind = actor_specs()[0].0;
    let id = st
        .wildlife
        .spawn_kind(kind, [100_000, 5_000, 5_500])
        .unwrap();
    let far_chunk = ChunkPos::new(6, 0, 0);
    st.set_forced_sim_chunks(BTreeSet::from([ChunkPos::new(0, 0, 0)]));
    let before = st.wildlife.actor_ledger_for_test().0;
    let people = [[0, 5_000, 0]];
    for step in 0..20 {
        st.step_falls_span_with_people(step * 50, (step + 1) * 50, &people)
            .unwrap();
    }
    assert_eq!(st.wildlife.actor_ledger_for_test().0, before);
    assert_eq!(st.wildlife.cadence.last_ms(id, 0), 1_000);

    st.set_forced_sim_chunks(BTreeSet::from([ChunkPos::new(0, 0, 0), far_chunk]));
    let mut single_step_control = rig();
    let cid = single_step_control
        .wildlife
        .spawn_kind(kind, [100_000, 5_000, 5_500])
        .unwrap();
    single_step_control.wildlife.cadence.record(cid, 1_000);
    st.step_falls_span_with_people(1_000, 1_200, &people)
        .unwrap();
    single_step_control
        .step_falls_span_with_people(1_000, 1_200, &people)
        .unwrap();
    let got = st.wildlife.actor_ledger_for_test().0;
    let want = single_step_control.wildlife.actor_ledger_for_test().0;
    assert_eq!(got, want, "恢复模拟后不应补走冻结区间");
}
