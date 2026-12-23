//! 跨岸线局部水面采样对照：四位置排水/浮心/力矩、全浸与全干对照、反向过岸、倾斜船体与船壳空腔。
mod common;
use common::{at, fill, world, DT};
use mw_motion::{Pose, Quat};
use mw_vehicle::{Cell, Cell3, Grid, Ground, Tune, World};

/// 仅 `z < 0` 有水、`z >= 0` 为陆地。
struct ShorelineNegZ;

impl Ground for ShorelineNegZ {
    fn solid(&self, at: Cell3) -> bool {
        at[1] < -20
    }
    fn toughness(&self, _: Cell3) -> f32 {
        1e9
    }
    fn water(&self, at: Cell3, _: i32) -> Option<f32> {
        (at[2] < 0).then_some(0.0)
    }
}

/// 反向岸线：仅 `z >= 0` 有水、`z < 0` 为陆地。
struct ShorelinePosZ;

impl Ground for ShorelinePosZ {
    fn solid(&self, at: Cell3) -> bool {
        at[1] < -20
    }
    fn toughness(&self, _: Cell3) -> f32 {
        1e9
    }
    fn water(&self, at: Cell3, _: i32) -> Option<f32> {
        (at[2] >= 0).then_some(0.0)
    }
}

/// 侧向岸线：仅 `x < 0` 有水、`x >= 0` 为陆地。
struct ShorelineNegX;

impl Ground for ShorelineNegX {
    fn solid(&self, at: Cell3) -> bool {
        at[1] < -20
    }
    fn toughness(&self, _: Cell3) -> f32 {
        1e9
    }
    fn water(&self, at: Cell3, _: i32) -> Option<f32> {
        (at[0] < 0).then_some(0.0)
    }
}

fn raft() -> Grid {
    let mut g = Grid::new();
    let wood = Cell::block(0.5, 60.0).with_physics(1.0, 1.05, true);
    fill(&mut g, [-1, 0, -6], [1, 0, 6], wood);
    g
}

fn pitch_pose(x: f64, y: f64, z: f64, angle_rad: f64) -> Pose {
    let half = angle_rad * 0.5;
    Pose {
        at: [x, y, z],
        turn: Quat([half.sin(), 0.0, 0.0, half.cos()]),
        ..Pose::REST
    }
}

fn roll_pose(x: f64, y: f64, z: f64, angle_rad: f64) -> Pose {
    let half = angle_rad * 0.5;
    Pose {
        at: [x, y, z],
        turn: Quat([0.0, 0.0, half.sin(), half.cos()]),
        ..Pose::REST
    }
}

#[test]
fn shore_four_positions_displacement_cob_and_torque() {
    let cases = [
        (-20.0_f64, 19.5_f32, -19.5_f32, 0.0_f64),
        (2.0_f64, 6.0_f32, -2.0_f32, 1.0_f64),
        (5.0_f64, 1.5_f32, -0.5_f32, 1.0_f64),
        (6.0_f64, 0.0_f32, 0.0_f32, 0.0_f64),
    ];
    let mut spin_x_at = [0.0_f64; 4];
    for (idx, (origin_z, exp_disp, exp_cob_z, spin_sign)) in cases.into_iter().enumerate() {
        let mut w = World::new(1.0 / 120.0, Tune::default());
        let id = w.add(raft(), &at(0.0, -0.5, origin_z)).unwrap();
        w.step(&ShorelineNegZ);
        let h = w.hydro_status(id).unwrap();
        let spin = w.pose(id).unwrap().spin;
        assert!(
            (h.displacement - exp_disp).abs() < 1e-3,
            "z={origin_z}: disp={}, expected={exp_disp} ({h:?})",
            h.displacement
        );
        if exp_disp > 0.0 {
            assert!(
                (h.buoyancy_center[2] - exp_cob_z).abs() < 1e-3,
                "z={origin_z}: cob_z={}, expected={exp_cob_z} ({h:?})",
                h.buoyancy_center[2]
            );
            assert!((h.buoyancy_center[1] + 0.25).abs() < 1e-3);
            assert!((h.buoyancy_center[0] - 0.5).abs() < 1e-3);
        }
        if spin_sign == 0.0 {
            assert!(
                spin[0].abs() < 1e-4,
                "z={origin_z}: expected zero pitch spin, got {spin:?}"
            );
        } else {
            assert!(
                spin[0] * spin_sign > 1e-3,
                "z={origin_z}: expected pitch spin sign {spin_sign}, got {spin:?}"
            );
        }
        spin_x_at[idx] = spin[0];
    }
    // 力矩比校验：z=2 处 (V=6, 臂长=4.5) 相对 z=5 处 (V=1.5, 臂长=6.0) 力矩比为 3:1。
    let ratio = spin_x_at[1] / spin_x_at[2];
    assert!(
        (ratio - 3.0).abs() < 0.05,
        "pitch torque ratio z=2 vs z=5 should be ~3.0, got {ratio:.4} ({spin_x_at:?})"
    );
}

#[test]
fn partial_shore_raft_does_not_hover_after_one_second() {
    let mut w = World::new(1.0 / 120.0, Tune::default());
    let id = w.add(raft(), &at(0.0, -0.5, 5.0)).unwrap();
    for _ in 0..120 {
        w.step(&ShorelineNegZ);
    }
    let p = w.pose(id).unwrap();
    assert!(
        p.at[1] < -0.55,
        "raft with 1/13 in water must sink rather than hover: {p:?}"
    );
    assert!(
        p.way_out([0.0, 0.0, -1.0])[1] > 0.05,
        "bow over water must pitch up relative to dry stern: {p:?}"
    );
}

#[test]
fn full_submerged_and_full_dry_controls_match_expectation() {
    let mut w = world();
    let wet_id = w.add(raft(), &at(0.0, -3.0, -20.0)).unwrap();
    let dry_id = w.add(raft(), &at(0.0, -3.0, 20.0)).unwrap();
    w.step(&ShorelineNegZ);
    let hw = w.hydro_status(wet_id).unwrap();
    let hd = w.hydro_status(dry_id).unwrap();
    assert!(
        (hw.displacement - 39.0).abs() < 1e-3,
        "full submerged raft disp should be 39.0: {hw:?}"
    );
    assert!((hw.buoyancy_center[0] - 0.5).abs() < 1e-3);
    assert!((hw.buoyancy_center[1] + 2.5).abs() < 1e-3);
    assert!((hw.buoyancy_center[2] + 19.5).abs() < 1e-3);
    assert!(w.pose(wet_id).unwrap().spin[0].abs() < 1e-4);

    assert_eq!(
        hd.displacement, 0.0,
        "full dry raft must have 0 disp: {hd:?}"
    );
    let g = w.tune.gravity as f64;
    let t = DT as f64;
    let expected_vy = -g * t;
    let actual_vy = w.pose(dry_id).unwrap().velocity[1];
    assert!(
        (actual_vy - expected_vy).abs() < 0.05,
        "full dry raft must free-fall: vy={actual_vy}, expected={expected_vy}"
    );
}

#[test]
fn reverse_shore_crossing_matches_expected_displacement_and_torque() {
    let cases = [
        (-5.0_f64, 3.0_f32, 1.0_f32, -1.0_f64),
        (-6.0_f64, 1.5_f32, 0.5_f32, -1.0_f64),
        (-7.0_f64, 0.0_f32, 0.0_f32, 0.0_f64),
    ];
    for (origin_z, exp_disp, exp_cob_z, spin_sign) in cases {
        let mut w = World::new(1.0 / 120.0, Tune::default());
        let id = w.add(raft(), &at(0.0, -0.5, origin_z)).unwrap();
        w.step(&ShorelinePosZ);
        let h = w.hydro_status(id).unwrap();
        let spin = w.pose(id).unwrap().spin;
        assert!(
            (h.displacement - exp_disp).abs() < 1e-3,
            "reverse z={origin_z}: disp={}, expected={exp_disp} ({h:?})",
            h.displacement
        );
        if exp_disp > 0.0 {
            assert!(
                (h.buoyancy_center[2] - exp_cob_z).abs() < 1e-3,
                "reverse z={origin_z}: cob_z={}, expected={exp_cob_z} ({h:?})",
                h.buoyancy_center[2]
            );
            assert!(
                spin[0] * spin_sign > 1e-3,
                "reverse z={origin_z}: expected stern-up (spin.x < 0), got {spin:?}"
            );
        } else {
            assert!(spin[0].abs() < 1e-4);
        }
    }
}

#[test]
fn tilted_hull_crossing_shore_keeps_cob_in_water_and_drops_dry_side() {
    // 纵摇船体跨越 z=0 岸线：船首 (-Z) 压入水中，船尾 (+Z) 处于干区。
    let pose = pitch_pose(0.0, -0.5, 2.0, -15.0_f64.to_radians());
    let mut w_shore = world();
    let id_shore = w_shore.add(raft(), &pose).unwrap();
    w_shore.step(&ShorelineNegZ);
    let hs = w_shore.hydro_status(id_shore).unwrap();

    let mut w_sea = world();
    let sea_pose = pitch_pose(0.0, -0.5, -20.0, -15.0_f64.to_radians());
    let id_sea = w_sea.add(raft(), &sea_pose).unwrap();
    w_sea.step(&ShorelineNegZ);
    let hf = w_sea.hydro_status(id_sea).unwrap();

    assert!(
        hs.displacement > 0.0 && hs.displacement < hf.displacement,
        "pitched raft over shore must displace less than full sea: shore={hs:?}, sea={hf:?}"
    );
    assert!(
        hs.buoyancy_center[2] < 0.0,
        "pitched raft CoB must stay inside wet region (z < 0): {hs:?}"
    );

    // 横摇船体跨越 x=0 岸线：左侧 (x < 0) 在水中，右侧 (x >= 0) 在陆地。
    let rpose = roll_pose(0.5, -0.5, 0.0, 25.0_f64.to_radians());
    let mut w_roll = world();
    let id_roll = w_roll.add(raft(), &rpose).unwrap();
    w_roll.step(&ShorelineNegX);
    let hr = w_roll.hydro_status(id_roll).unwrap();
    assert!(
        hr.displacement > 0.0 && hr.buoyancy_center[0] < 0.0,
        "rolled raft CoB must stay inside wet region (x < 0): {hr:?}"
    );
    assert!(
        w_roll.pose(id_roll).unwrap().spin[2] < -1e-3,
        "wet port side (-X) must produce negative roll torque (spin.z < 0): {:?}",
        w_roll.pose(id_roll).unwrap().spin
    );

    // 倒置船体 (180° 横摇) 局部边缘入水，确认足迹采样涵盖顶角。
    let inv_pose = roll_pose(0.0, 0.5, 4.0, std::f64::consts::PI);
    let mut w_inv = world();
    let id_inv = w_inv.add(raft(), &inv_pose).unwrap();
    w_inv.step(&ShorelineNegZ);
    let hi = w_inv.hydro_status(id_inv).unwrap();
    assert!(
        hi.displacement > 0.0 && hi.displacement < 19.5 && hi.buoyancy_center[2] < 0.0,
        "inverted raft partially over shore must receive partial wet buoyancy: {hi:?}"
    );
}

#[test]
fn sealed_hull_over_shore_excludes_dry_cavity_displacement() {
    let steel = Cell::block(7.8 * 0.20, 120.0).with_physics(0.20, 1.05, true);
    let mut g = Grid::new();
    fill(&mut g, [-2, 0, -4], [2, 2, 4], steel);
    for x in -1..=1 {
        for y in 1..=2 {
            for z in -3..=3 {
                g.remove([x, y, z]);
            }
        }
    }
    let mut w_sea = world();
    let id_sea = w_sea.add(g.clone(), &at(0.0, -2.0, -20.0)).unwrap();
    w_sea.step(&ShorelineNegZ);
    let h_sea = w_sea.hydro_status(id_sea).unwrap();

    let mut w_shore = world();
    let id_shore = w_shore.add(g, &at(0.0, -2.0, 2.0)).unwrap();
    w_shore.step(&ShorelineNegZ);
    let h_shore = w_shore.hydro_status(id_shore).unwrap();

    assert!(
        h_shore.displacement > 0.0 && h_shore.displacement < h_sea.displacement * 0.5,
        "dry hold cavity must not displace water: shore={h_shore:?}, sea={h_sea:?}"
    );
    assert!(
        h_shore.cavity_air_submerged < h_sea.cavity_air_submerged * 0.5,
        "dry cavity air must not count as submerged: shore={h_shore:?}, sea={h_sea:?}"
    );
    assert!(
        h_shore.buoyancy_center[2] < 0.0,
        "barge CoB over shore must stay in wet region (z < 0): {h_shore:?}"
    );
}
