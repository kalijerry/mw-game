//! 额外维度普通掉落物与出舱迁移归属、运动分派、隔离与存读档回归测试。

use super::{build_platform_world, empty_plan};
use crate::authority::drop_space::plan_pickup;
use crate::authority::exec_throw;
use crate::authority::state::AuthorityState;
use mw_mod_drops::{DropLocation, DropsSnapshot, DEFAULT_FRAME, DROPS_ID};
use mw_runtime::RawCmd;
use mw_session::PlayerId;
use mw_worldgen::dimension::DimensionId;

pub(super) fn submit_drops(st: &mut AuthorityState, op: u64, payload: impl Into<Vec<u8>>) {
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

pub(super) fn build_with_other_dim() -> (AuthorityState, DimensionId) {
    let (mut st, _) = build_platform_world(empty_plan(), 0);
    let (other_st, _) = build_platform_world(empty_plan(), 0);
    let other_field = other_st.drop_field.clone();
    let other_space = other_st.space_drops.clone();
    let other = DimensionId::parse("base:other").unwrap();
    other_space.set_dim(other.as_str());
    st.add_extra_dim_for_test(other.clone(), other_st.dim.world, Default::default());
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
    for dim in [main, other] {
        st.in_dim(&dim, |st| {
            let dim_s = dim.as_str();
            let want = DropLocation::with_frame(dim_s, None, DEFAULT_FRAME);
            assert_eq!(st.cur_dim_gravity_accel(), [0.0, -20.0, 0.0]);
            st.stand_for_test(p, [2.5, 1.0, 2.5]);
            submit_drops(st, 1, b"spawn 2500 4500 2500 0 0 0 0 1 0".to_vec());
            // 步进前即验证普通生成已通过 set_dim + commands 写入正确归属。
            let pre = st.world.snapshot_of::<DropsSnapshot>(DROPS_ID).unwrap().1;
            assert_eq!(pre.location_of(0), want);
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
        // 0:外层, 1:附着空间, 2:自定义参考系, 3:第三方维度, 4:显式主世界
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
        submit_drops(
            st,
            5,
            b"spawn_in 2500 4500 2500 0 0 0 0 1 0 base:overworld 0 base:world".to_vec(),
        );
        for id in [1u64, 2, 3, 4] {
            let mut expect = Vec::new();
            assert!(plan_pickup(st, p, id, 0, &mut expect).is_err(), "id={id}");
        }
        for _ in 0..20 {
            st.step_world().unwrap();
        }
        let snap = st.world.snapshot_of::<DropsSnapshot>(DROPS_ID).unwrap().1;
        let by_id = |id: u64| snap.drops.iter().find(|d| d.id == id).unwrap();
        assert!((by_id(0).pos[1] - 1.125).abs() < 0.05);
        assert_eq!(by_id(0).count, 2, "evacuated drop 1 merges into drop 0");
        assert_eq!(snap.location_of(0).dim, "base:other");
        // 自定义参考系、第三方维度与显式主世界均保持零重力悬空且拒拾取。
        for id in [2u64, 3, 4] {
            assert!((by_id(id).pos[1] - 4.5).abs() < 1e-4, "id={id} drifted");
            let mut expect = Vec::new();
            assert!(plan_pickup(st, p, id, 0, &mut expect).is_err(), "id={id}");
        }
        assert_eq!(snap.location_of(4), DropLocation::overworld());
        // 切换 cur_dim 到主世界（不切换 world），不得拾取 base:other 掉落物。
        st.route.cur_dim = DimensionId::main();
        let mut expect = Vec::new();
        assert!(plan_pickup(st, p, 0, 0, &mut expect).is_err());
        st.route.cur_dim = other.clone();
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
    st.catalog.explicit_items = true;
    let main_bytes = exec_throw::payload_in(&st, None, None, &stage).unwrap();
    assert!(std::str::from_utf8(&main_bytes)
        .unwrap()
        .starts_with("spawn "));

    st.in_dim(&other, |st| {
        st.catalog.explicit_items = true;
        st.sync_drop_fields();
        let outer_bytes = exec_throw::payload_in(st, None, None, &stage).unwrap();
        let outer_text = std::str::from_utf8(&outer_bytes).unwrap();
        assert!(
            outer_text.starts_with("spawn_in ") && outer_text.ends_with(" base:other 0 base:world")
        );
        let deck = DropLocation::in_space(other.as_str(), 7);
        let deck_bytes = exec_throw::payload_in(st, Some(&deck), None, &stage).unwrap();
        let deck_text = std::str::from_utf8(&deck_bytes).unwrap();
        assert!(
            deck_text.starts_with("spawn_in ") && deck_text.ends_with(" base:other 1 7 space:7")
        );

        // 往返提交：抛物载荷、普通 spawn 与显式 spawn_in base:other 归属一致并合并。
        submit_drops(st, 1, outer_bytes);
        submit_drops(st, 2, b"spawn 2500 2000 2500 0 0 0 0 1 0".to_vec());
        submit_drops(
            st,
            3,
            b"spawn_in 2500 2000 2500 0 0 0 0 2 0 base:other 0 base:world".to_vec(),
        );
        for _ in 0..20 {
            st.step_world().unwrap();
        }
        let snap = st.world.snapshot_of::<DropsSnapshot>(DROPS_ID).unwrap().1;
        assert_eq!(snap.drops.len(), 1, "same-dim outer drops should merge");
        assert_eq!(snap.drops[0].count, 4);
        assert_eq!(
            snap.location_of(snap.drops[0].id),
            DropLocation::with_frame("base:other", None, DEFAULT_FRAME)
        );
    })
    .unwrap();
}
