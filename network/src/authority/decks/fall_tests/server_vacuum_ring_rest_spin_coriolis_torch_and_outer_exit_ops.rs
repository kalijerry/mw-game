//! 从 `fall_tests` 拆出：`server_vacuum_ring_rest_spin_coriolis_torch_and_outer_exit`、`server_save_reload_preserves_midair_sand_without_loss_duplication_or_impulse`。

use super::*;

#[test]
fn server_vacuum_ring_rest_spin_coriolis_torch_and_outer_exit() {
    let mut st = build_host();
    let blocks = st.deck_blocks().unwrap();
    let rest_ring = add_vacuum_ring(&mut st, [0.0, 200.0, 0.0], 0.0);
    let start = BlockPos::new(20, 6, 10);
    st.decks
        .set_on_ring(rest_ring, start, SAND, &*blocks)
        .unwrap();
    step_ticks(&mut st, 25);
    assert_eq!(st.decks.spaces.get(rest_ring).unwrap().get(start), SAND);
    assert_eq!(st.decks.fall.body_count(), 0);

    let run_spin = |lap: f64| -> Coord {
        let mut s = build_host();
        let b = s.deck_blocks().unwrap();
        let k = add_vacuum_ring(&mut s, [0.0, 200.0, 0.0], lap);
        let rev0 = s.decks.ring_revision(k);
        s.decks
            .set_on_ring(k, BlockPos::new(20, 8, 10), SAND, &*b)
            .unwrap();
        step_ticks(&mut s, 60);
        assert!(s.decks.ring_revision(k) > rev0, "落定应推进 ring_revision");
        assert_eq!(s.decks.fall.body_count(), 0);
        find_sand_u(&s, k, 10).expect("旋转真空环沙块应落定到内甲板")
    };
    let u_fwd = run_spin(12.0);
    let u_rev = run_spin(-12.0);
    assert_ne!(
        u_fwd, u_rev,
        "正转({u_fwd})与反转({u_rev})科里奥利偏转应反向"
    );

    let mut st_torch = build_host();
    let b = st_torch.deck_blocks().unwrap();
    let k_torch = add_vacuum_ring(&mut st_torch, [0.0, 200.0, 0.0], 24.0);
    for du in -2..=2 {
        st_torch
            .decks
            .set_on_ring(k_torch, BlockPos::new(coord(20 + du), 0, 10), TORCH, &*b)
            .unwrap();
    }
    st_torch
        .decks
        .set_on_ring(k_torch, BlockPos::new(20, 3, 10), SAND, &*b)
        .unwrap();
    step_ticks(&mut st_torch, 50);
    let (_, drops) = st_torch
        .world
        .snapshot_of::<DropsSnapshot>(DROPS_ID)
        .unwrap();
    let space_loc = DropLocation::in_space("base:overworld", k_torch.0);
    assert!(
        drops
            .drops
            .iter()
            .any(|d| drops.location_of(d.id) == space_loc),
        "落到非整格火把应生成附着空间内权威掉落物"
    );

    let mut st_out = build_host();
    let k_out = add_vacuum_ring(&mut st_out, [0.0, 200.0, 0.0], 15.0);
    let shape = RingShape::legacy();
    let s_outer = coord((shape.around() / 2 + 10) as i32);
    let outer_start = BlockPos::new(20, 2, s_outer);
    st_out
        .decks
        .spaces
        .get_mut(k_out)
        .unwrap()
        .set(outer_start, SAND);
    st_out.decks.notify_fall_cell(k_out, outer_start);
    let mut saw_loose = false;
    for _ in 0..120 {
        step_ticks(&mut st_out, 1);
        if let Some(yard) = st_out.decks.yard.as_ref() {
            if let Some(loose_key) = yard.loose_keys.iter().next().copied() {
                let pose = yard.fleet.pose(loose_key).expect("外层刚体姿态存在");
                let speed = (pose.velocity[0].powi(2)
                    + pose.velocity[1].powi(2)
                    + pose.velocity[2].powi(2))
                .sqrt();
                assert!(speed > 1.0, "外甲板甩出外层刚体应携带切向初速度");
                saw_loose = true;
                break;
            }
        }
    }
    assert!(saw_loose, "外甲板离心甩出应交接为外层无核心刚体");
}

#[test]
fn server_save_reload_preserves_midair_sand_without_loss_duplication_or_impulse() {
    let dir = std::env::temp_dir().join(format!("mw-space-fall-srv-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);

    let mut st = build_host();
    let blocks = st.deck_blocks().unwrap();
    let key = add_vacuum_ring(&mut st, [0.0, 200.0, 0.0], 18.0);
    let start = BlockPos::new(20, 8, 10);
    st.decks.set_on_ring(key, start, SAND, &*blocks).unwrap();

    for _ in 0..20 {
        step_ticks(&mut st, 1);
        if st.decks.fall.body_count() == 1 {
            break;
        }
    }
    assert_eq!(st.decks.fall.body_count(), 1);
    step_ticks(&mut st, 3);
    let saved_body = st.decks.fall.bodies().next().unwrap().clone();
    assert_eq!(st.decks.spaces.get(key).unwrap().get(start), AIR);

    let mut store = mw_save::DirStore::create(&dir, &*blocks, Default::default()).unwrap();
    store.begin_batch();
    st.decks.save(&mut store, &*blocks).unwrap();
    store.flush().unwrap();

    let mut reopened = build_host();
    let mut store2 = mw_save::DirStore::open(&dir, &*blocks).unwrap();
    reopened.decks = Decks::open(&mut store2, &*blocks).unwrap();
    assert_eq!(reopened.decks.fall.body_count(), 1);
    let loaded_body = reopened.decks.fall.bodies().next().unwrap().clone();
    assert_eq!(loaded_body.pos, saved_body.pos);
    assert_eq!(loaded_body.vel, saved_body.vel);

    reopened.world.advance(10_000).unwrap();
    reopened.step_space_fall().unwrap();
    let after_one = reopened
        .decks
        .fall
        .bodies()
        .next()
        .expect("首拍不得因补帧瞬移");
    let dv = ((after_one.vel[0] - saved_body.vel[0]).powi(2)
        + (after_one.vel[1] - saved_body.vel[1]).powi(2)
        + (after_one.vel[2] - saved_body.vel[2]).powi(2))
    .sqrt();
    assert!(dv < 2.0, "读档首拍不得产生补帧假冲量，实得 |dv| = {dv:.3}");

    step_ticks(&mut reopened, 80);
    assert_eq!(reopened.decks.fall.body_count(), 0);
    let total_sand = reopened
        .decks
        .spaces
        .get(key)
        .unwrap()
        .cells()
        .into_iter()
        .filter(|&(_, b)| b == SAND)
        .count();
    assert_eq!(total_sand, 1, "重启落定后应恰好保留 1 块沙，不丢块不重复");

    let _ = std::fs::remove_dir_all(&dir);
}
