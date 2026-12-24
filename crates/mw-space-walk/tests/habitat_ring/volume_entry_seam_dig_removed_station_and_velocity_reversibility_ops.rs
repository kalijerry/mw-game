//! 从 `habitat_ring` 拆出：`volume_entry_seam_dig_removed_station_and_velocity_reversibility`。

use super::*;

#[test]
fn volume_entry_seam_dig_removed_station_and_velocity_reversibility() {
    let (reg, mut spaces, key) = make_ring_world();
    let omega = TAU / 30.0;
    let placed = ring_placed(omega, 0.0);
    let sample = ring_sample(omega, 0.0);
    let hold = Hold::Field {
        enter: 12.0,
        leave: 16.0,
    };
    let land = GridView::flat();

    // 进入舱内但未触地：in_volume=true, feet_touching=false, normal_load=0, on_ground=false。
    let near_deck = Vec3::from(placed.point_out([10.0, 5.0, 10.5]).map(|v| v as f32));
    let mut player = Player::new(near_deck, PlayerConfig::default());
    let mut rider = Rider::default();
    let near = Nearby {
        key,
        space: spaces.get(key).unwrap(),
        placed,
        hold,
        priority: 0,
    };
    let out = rider.update(&mut player, &[near], &land, &reg, 1.0 / 60.0);
    assert!(out.switched && rider.current() == Some(key));
    assert!(rider.contact().in_volume && !rider.contact().feet_touching);
    assert_eq!(rider.contact().normal_load_per_mass, 0.0);
    assert!(!player.body.on_ground);

    // 同一时刻地面 -> 空间 -> 地面速度严格可逆。
    let outer = Mover {
        at: [10.0, 270.0, 0.0],
        velocity: [3.0, -1.5, 2.0],
    };
    let back = leave_frame(&placed, enter_frame(&placed, outer));
    for i in 0..3 {
        assert!((back.velocity[i] - outer.velocity[i]).abs() < 1e-6);
    }

    // 跨首尾接缝与脚下挖空。
    let mut rider_on = Rider::inside(key, placed);
    let mut p_seam = Player::new(Vec3::new(479.9, 0.0, 10.5), PlayerConfig::default());
    p_seam.body.vel = Vec3::new(2.0, 0.0, 0.0);
    let near = Nearby {
        key,
        space: spaces.get(key).unwrap(),
        placed,
        hold,
        priority: 0,
    };
    for _ in 0..20 {
        rider_on.step_ring_physics(
            &mut p_seam,
            &near,
            &sample,
            &MoveInput::default(),
            &reg,
            1.0 / 60.0,
        );
    }
    assert!((0.0..480.0).contains(&p_seam.body.pos.x));
    assert!(p_seam.body.on_ground);

    // 挖空脚下：立即失重无支撑。
    let (bx, bz) = (
        p_seam.body.pos.x.floor() as i32,
        p_seam.body.pos.z.floor() as i32,
    );
    for dx in -1..=1 {
        for dz in -1..=1 {
            spaces
                .get_mut(key)
                .unwrap()
                .set(BlockPos::new(coord(bx + dx), -1, coord(bz + dz)), AIR);
        }
    }
    let near = Nearby {
        key,
        space: spaces.get(key).unwrap(),
        placed,
        hold,
        priority: 0,
    };
    let c_hole = rider_on.step_ring_physics(
        &mut p_seam,
        &near,
        &sample,
        &MoveInput::default(),
        &reg,
        1.0 / 60.0,
    );
    assert!(!c_hole.feet_touching && c_hole.normal_load_per_mass == 0.0 && !p_seam.body.on_ground);

    // 站体移除：安全退回外层且保持视点处世界速度。
    let eye_pos = p_seam.body.pos.as_vec3() + Vec3::Y * p_seam.body.eye_height;
    let vel_before = leave_frame(
        &placed,
        Mover {
            at: eye_pos.as_dvec3().to_array(),
            velocity: p_seam.body.vel.as_dvec3().to_array(),
        },
    );
    let out_gone = rider_on.update(&mut p_seam, &[], &land, &reg, 1.0 / 60.0);
    assert!(out_gone.switched && rider_on.current().is_none());
    for i in 0..3 {
        assert!((f64::from(p_seam.body.vel[i]) - vel_before.velocity[i]).abs() < 1e-4);
    }

    // #2079 三类分区受力来源核对。
    let cases = [
        (Zone::Inner, 3.0, false, ForceSource::CentrifugalAndContact),
        (Zone::Outer, 3.0, false, ForceSource::Unsupported),
        (Zone::Outer, 3.0, true, ForceSource::ExplicitConstraint),
        (Zone::Rim, 2.0, false, ForceSource::CentrifugalAndContact),
    ];
    for (zone, load, held, want) in cases {
        assert_eq!(ring_force_source(zone, load, held), want);
    }
}
