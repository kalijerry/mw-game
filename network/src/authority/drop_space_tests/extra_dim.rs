//! 额外维度普通掉落物与出舱迁移归属、运动分派、隔离与存读档回归测试。

use super::{build_platform_world, empty_plan};
use crate::authority::drop_space::plan_pickup;
use crate::authority::state::AuthorityState;
use crate::authority::{exec_throw, pack_wire};
use mw_mod_drops::{DropLocation, DropsSnapshot, DEFAULT_FRAME, DROPS_ID};
use mw_runtime::{MemoryStore, ModuleSet, RawCmd, WorldConfig};
use mw_session::PlayerId;
use mw_worldgen::dimension::DimensionId;

fn submit_drops(st: &mut AuthorityState, op: u64, payload: impl Into<Vec<u8>>) {
    let rev = st.world.revision(DROPS_ID).unwrap();
    st.world
        .submit(RawCmd {
            target: DROPS_ID.into(),
            player: 1,
            op,
            expected_revision: rev,
            payload: payload.into(),
        })
        .unwrap();
}

fn build_with_other_dim() -> (AuthorityState, DimensionId) {
    let (mut st, _) = build_platform_world(empty_plan(), 0);
    let (other_st, _) = build_platform_world(empty_plan(), 0);
    let other_field = other_st.drop_field.clone();
    let other_space = other_st.space_drops.clone();
    let other = DimensionId::parse("base:other").unwrap();
    st.add_extra_dim_for_test(other.clone(), other_st.world, Default::default());
    st.in_dim(&other, |st| {
        st.drop_field = other_field;
        st.space_drops = other_space;
    })
    .unwrap();
    (st, other)
}

#[test]
fn extra_dim_normal_and_evacuated_drops_land_and_are_pickable() {
    let (mut st, other) = build_with_other_dim();
    let main = DimensionId::main();
    let p = PlayerId(10);
    st.admit_player(p, None, [2.5, 1.0, 2.5], 0);

    for dim in [main.clone(), other.clone()] {
        st.in_dim(&dim, |st| {
            let dim_s = dim.as_str();
            assert_eq!(st.cur_dim_gravity_accel(), [0.0, -20.0, 0.0]);
            st.stand_for_test(p, [2.5, 1.0, 2.5]);
            submit_drops(st, 1, b"spawn 2500 4500 2500 0 0 0 0 1 0".to_vec());
            submit_drops(
                st,
                2,
                format!("spawn_in 5500 4500 2500 0 0 0 0 1 0 {dim_s} 1 77 space:77").into_bytes(),
            );
            for _ in 0..20 {
                st.step_world().unwrap();
            }
            let snap = st.world.snapshot_of::<DropsSnapshot>(DROPS_ID).unwrap().1;
            assert_eq!(snap.drops.len(), 2);
            let want = DropLocation::with_frame(dim_s, None, DEFAULT_FRAME);
            for d in &snap.drops {
                assert_eq!(snap.location_of(d.id), want, "dim={dim_s} id={}", d.id);
                assert!((d.pos[1] - 1.125).abs() < 0.05, "dim={dim_s} id={}", d.id);
                let mut expect = Vec::new();
                plan_pickup(st, p, d.id, 0, &mut expect)
                    .unwrap_or_else(|e| panic!("dim={dim_s} id={} pickable: {e}", d.id));
            }
        })
        .unwrap();
    }
}

#[test]
fn extra_dim_preserves_cross_dim_cabin_and_custom_frame_isolation() {
    let (mut st, other) = build_with_other_dim();
    let p = PlayerId(10);
    st.admit_player(p, None, [2.5, 1.0, 2.5], 0);

    st.in_dim(&other, |st| {
        st.sync_drop_fields();
        st.stand_for_test(p, [2.5, 1.0, 2.5]);
        // 0: 外层生成, 1: 附着空间, 2: 自定义参考系, 3: 第三方维度
        submit_drops(st, 1, b"spawn 2500 4500 2500 0 0 0 0 1 0".to_vec());
        submit_drops(
            st,
            2,
            b"spawn_in 2500 4500 2500 0 0 0 0 1 0 base:other 1 7 space:7".to_vec(),
        );
        submit_drops(
            st,
            3,
            b"spawn_in 2500 4500 2500 0 0 0 0 1 0 base:other 0 custom:frame".to_vec(),
        );
        submit_drops(
            st,
            4,
            b"spawn_in 2500 4500 2500 0 0 0 0 1 0 base:third 0 base:world".to_vec(),
        );
        // 步进前验证未迁出的附着空间、自定义参考系与第三方维度均拒绝同维外层拾取。
        for isolated_id in [1u64, 2, 3] {
            let mut expect = Vec::new();
            assert!(
                plan_pickup(st, p, isolated_id, 0, &mut expect).is_err(),
                "drop {isolated_id} must be rejected by outer player"
            );
        }
        for _ in 0..20 {
            st.step_world().unwrap();
        }
        let snap = st.world.snapshot_of::<DropsSnapshot>(DROPS_ID).unwrap().1;
        let by_id = |id: u64| snap.drops.iter().find(|d| d.id == id).unwrap();
        let outer = by_id(0);
        assert!((outer.pos[1] - 1.125).abs() < 0.05);
        assert_eq!(outer.count, 2, "evacuated drop 1 should merge into drop 0");
        assert_eq!(snap.location_of(0).dim, "base:other");
        // 自定义参考系与第三方维度保持零重力悬空，不落入本维度地面。
        assert!((by_id(2).pos[1] - 4.5).abs() < 1e-4);
        assert!((by_id(3).pos[1] - 4.5).abs() < 1e-4);
        // 步进后自定义参考系与第三方维度仍拒绝同维外层拾取。
        for isolated_id in [2u64, 3] {
            let mut expect = Vec::new();
            assert!(
                plan_pickup(st, p, isolated_id, 0, &mut expect).is_err(),
                "drop {isolated_id} must remain rejected after step"
            );
        }
        // 切换 cur_dim 到主世界（不切换 world），不得拾取 base:other 掉落物。
        st.cur_dim = DimensionId::main();
        let mut expect = Vec::new();
        assert!(
            plan_pickup(st, p, 0, 0, &mut expect).is_err(),
            "overworld player must not pick up base:other drop"
        );
        st.cur_dim = other.clone();
    })
    .unwrap();
}

#[test]
fn extra_dim_throw_payload_and_same_dim_merge() {
    let (mut st, other) = build_with_other_dim();
    let stage = {
        use mw_mod_drops::{DropsDomain, DropsStage, Plan};
        use mw_runtime::action::{Domain, ResKey};
        let mut s = DropsStage::default();
        let view = exec_throw::SpawnView::new(&st);
        let plan = Plan::Spawn {
            pos: [2.5, 2.0, 2.5],
            vel: [0.0; 3],
            key: ResKey::plain("base:stone"),
            count: 1,
            delay_ms: 0,
            scatter: false,
            piles: 1,
        };
        DropsDomain::apply(&view, &mut s, &plan).unwrap();
        s
    };
    st.explicit_items = true;
    // 主世界外层保持原样 spawn 命令。
    let main_bytes = exec_throw::payload_in(&st, None, None, &stage).unwrap();
    assert!(
        std::str::from_utf8(&main_bytes)
            .unwrap()
            .starts_with("spawn "),
        "overworld throw should keep plain spawn"
    );

    st.in_dim(&other, |st| {
        st.explicit_items = true;
        st.sync_drop_fields();
        let outer_bytes = exec_throw::payload_in(st, None, None, &stage).unwrap();
        let outer_text = std::str::from_utf8(&outer_bytes).unwrap();
        assert!(
            outer_text.starts_with("spawn_in ") && outer_text.ends_with(" base:other 0 base:world"),
            "extra dim outer throw should encode dim: {outer_text}"
        );
        let deck = DropLocation::in_space(other.as_str(), 7);
        let deck_bytes = exec_throw::payload_in(st, Some(&deck), None, &stage).unwrap();
        let deck_text = std::str::from_utf8(&deck_bytes).unwrap();
        assert!(
            deck_text.starts_with("spawn_in ") && deck_text.ends_with(" base:other 1 7 space:7"),
            "extra dim deck throw should encode space: {deck_text}"
        );

        // 相同初态下普通 spawn 与显式 spawn_in base:other 归属一致并可合并。
        submit_drops(st, 1, b"spawn 2500 4500 2500 0 0 0 0 1 0".to_vec());
        submit_drops(
            st,
            2,
            b"spawn_in 2500 4500 2500 0 0 0 0 2 0 base:other 0 base:world".to_vec(),
        );
        for _ in 0..20 {
            st.step_world().unwrap();
        }
        let snap = st.world.snapshot_of::<DropsSnapshot>(DROPS_ID).unwrap().1;
        assert_eq!(snap.drops.len(), 1, "same-dim outer drops should merge");
        assert_eq!(snap.drops[0].count, 3);
        assert_eq!(
            snap.location_of(snap.drops[0].id),
            DropLocation::with_frame("base:other", None, DEFAULT_FRAME)
        );
    })
    .unwrap();
}

#[test]
fn extra_dim_and_overworld_save_restore_compatibility() {
    // 1. 额外维度存读档（含普通 spawn 与迁出后的掉落物）保持 base:other 归属与重力落体。
    let (mut st, other) = build_with_other_dim();
    let p = PlayerId(10);
    st.admit_player(p, None, [2.5, 1.0, 2.5], 0);
    let mut mem = MemoryStore::default();
    st.in_dim(&other, |st| {
        st.sync_drop_fields();
        submit_drops(st, 1, b"spawn 2500 4500 2500 0 0 0 0 2 0".to_vec());
        submit_drops(
            st,
            2,
            b"spawn_in 5500 4500 2500 0 0 0 0 3 0 base:other 1 77 space:77".to_vec(),
        );
        st.step_world().unwrap();
        st.world.save(&mut mem).unwrap();
    })
    .unwrap();

    let (mut restored, other2) = build_with_other_dim();
    restored.admit_player(p, None, [2.5, 1.0, 2.5], 0);
    restored
        .in_dim(&other2, |st| {
            st.stand_for_test(p, [2.5, 1.0, 2.5]);
            st.world.load(&mut mem).unwrap();
            for _ in 0..20 {
                st.step_world().unwrap();
            }
            let snap = st.world.snapshot_of::<DropsSnapshot>(DROPS_ID).unwrap().1;
            assert_eq!(snap.drops.len(), 2);
            let want = DropLocation::with_frame("base:other", None, DEFAULT_FRAME);
            for d in &snap.drops {
                assert_eq!(snap.location_of(d.id), want);
                assert!((d.pos[1] - 1.125).abs() < 0.05);
                let mut expect = Vec::new();
                plan_pickup(st, p, d.id, 0, &mut expect).unwrap();
            }
        })
        .unwrap();

    // 2. 主世界旧格式（无 locs 表）读回主世界仍归属 base:overworld，读回额外维度归属该维度。
    let mut legacy_store = MemoryStore::default();
    let (mut ow, _) = build_platform_world(empty_plan(), 0);
    submit_drops(&mut ow, 1, b"spawn 2500 4500 2500 0 0 0 0 1 0".to_vec());
    ow.world.save(&mut legacy_store).unwrap();

    let (mut ow_restored, _) = build_platform_world(empty_plan(), 0);
    ow_restored.admit_player(p, None, [2.5, 1.0, 2.5], 0);
    ow_restored.stand_for_test(p, [2.5, 1.0, 2.5]);
    ow_restored.world.load(&mut legacy_store).unwrap();
    for _ in 0..20 {
        ow_restored.step_world().unwrap();
    }
    let ow_snap = ow_restored
        .world
        .snapshot_of::<DropsSnapshot>(DROPS_ID)
        .unwrap()
        .1;
    assert_eq!(ow_snap.location_of(0), DropLocation::overworld());
    assert!((ow_snap.drops[0].pos[1] - 1.125).abs() < 0.05);
    let mut expect = Vec::new();
    plan_pickup(&ow_restored, p, 0, 0, &mut expect).unwrap();

    // 无 space_resolver 的独立世界读取 v5 额外维度存档，仍保留 base:other 归属。
    let (_, names, _) = super::make_blocks();
    let mut plain_set = ModuleSet::new();
    pack_wire::add_drops(&mut plain_set, Some(&empty_plan()), &names, None);
    let mut plain_world = plain_set
        .build(WorldConfig {
            tick_ms: 50,
            threads: 1,
            ..Default::default()
        })
        .unwrap();
    plain_world.load(&mut mem).unwrap();
    let plain_snap = plain_world
        .snapshot_of::<DropsSnapshot>(DROPS_ID)
        .unwrap()
        .1;
    let want = DropLocation::with_frame("base:other", None, DEFAULT_FRAME);
    assert_eq!(plain_snap.location_of(0), want);
    assert_eq!(plain_snap.location_of(1), want);
}
