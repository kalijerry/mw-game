//! 额外维度存读档（内层 v6 位置表）、主世界旧格式（内层 v4 无位置表）迁移与无解析器读档回归测试。

use super::extra_dim::{build_with_other_dim, submit_drops};
use super::{build_platform_world, empty_plan, make_blocks};
use crate::authority::drop_space::plan_pickup;
use crate::authority::pack_wire;
use mw_mod_drops::{DropLocation, DropsSnapshot, DEFAULT_FRAME, DROPS_ID};
use mw_runtime::{MemoryStore, ModuleSet, WorldConfig};
use mw_session::PlayerId;

#[test]
fn extra_dim_and_overworld_save_restore_compatibility() {
    let want_other = DropLocation::with_frame("base:other", None, DEFAULT_FRAME);
    let p = PlayerId(10);
    // 1. 额外维度存读档（内层 v6 含 locs 表：普通 spawn、迁出与显式主世界隔离堆）。
    let (mut st, other) = build_with_other_dim();
    let mut mem = MemoryStore::default();
    st.in_dim(&other, |st| {
        st.sync_drop_fields();
        submit_drops(st, 1, b"spawn 2500 4500 2500 0 0 0 0 2 0".to_vec());
        submit_drops(
            st,
            2,
            b"spawn_in 5500 4500 2500 0 0 0 0 3 0 base:other 1 77 space:77".to_vec(),
        );
        submit_drops(
            st,
            3,
            b"spawn_in 7500 4500 2500 0 0 0 0 1 0 base:overworld 0 base:world".to_vec(),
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
            assert_eq!(snap.drops.len(), 3);
            for id in [0u64, 1] {
                let d = snap.drops.iter().find(|d| d.id == id).unwrap();
                assert_eq!(snap.location_of(id), want_other);
                assert!((d.pos[1] - 1.125).abs() < 0.05);
                let mut expect = Vec::new();
                plan_pickup(st, p, id, 0, &mut expect).unwrap();
            }
            // locs 表中省略的显式主世界条目读回额外维度后仍保持隔离。
            let ow = snap.drops.iter().find(|d| d.id == 2).unwrap();
            assert_eq!(snap.location_of(2), DropLocation::overworld());
            assert!((ow.pos[1] - 4.5).abs() < 1e-4);
            let mut expect = Vec::new();
            assert!(plan_pickup(st, p, 2, 0, &mut expect).is_err());
        })
        .unwrap();

    // 2. 旧格式（内层 v4，无 locs 表）分别读回主世界与额外维度。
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

    // 旧格式读回已绑定 dim 的额外维度时规范化为该维度，且可与新 spawn 合并。
    let (mut ex_restored, other3) = build_with_other_dim();
    ex_restored.admit_player(p, None, [2.5, 1.0, 2.5], 0);
    ex_restored
        .in_dim(&other3, |st| {
            st.stand_for_test(p, [2.5, 1.0, 2.5]);
            st.world.load(&mut legacy_store).unwrap();
            let pre = st.world.snapshot_of::<DropsSnapshot>(DROPS_ID).unwrap().1;
            assert_eq!(pre.location_of(0), want_other);
            submit_drops(st, 2, b"spawn 2500 4500 2500 0 0 0 0 2 0".to_vec());
            for _ in 0..20 {
                st.step_world().unwrap();
            }
            let snap = st.world.snapshot_of::<DropsSnapshot>(DROPS_ID).unwrap().1;
            assert_eq!(snap.drops.len(), 1, "legacy and new spawn should merge");
            assert_eq!(snap.drops[0].count, 3);
            assert_eq!(snap.location_of(snap.drops[0].id), want_other);
            assert!((snap.drops[0].pos[1] - 1.125).abs() < 0.05);
            let mut expect = Vec::new();
            plan_pickup(st, p, snap.drops[0].id, 0, &mut expect).unwrap();
        })
        .unwrap();

    // 无 space_resolver 的独立世界读取额外维度存档，仍保留 base:other 与主世界归属。
    let (_, names, _) = make_blocks();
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
    assert_eq!(plain_snap.location_of(0), want_other);
    assert_eq!(plain_snap.location_of(1), want_other);
    assert_eq!(plain_snap.location_of(2), DropLocation::overworld());
}
