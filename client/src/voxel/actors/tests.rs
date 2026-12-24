//! `actors` 的测试。

use super::*;

#[test]
fn interpolation_clamps_and_wraps_yaw_shortest_arc() {
    let motion = [ActorMotion {
        id: 7,
        kind_name: "base:wanderer".into(),
        prev_pos_mm: [0, 64_000, 0],
        curr_pos_mm: [2_000, 64_000, -4_000],
        prev_yaw_mdeg: 350_000,
        curr_yaw_mdeg: 10_000,
        vel_mm_s: [0; 3],
        half_width_mm: 350,
        height_mm: 1_200,
    }];
    let mid = &interpolate_actors(&motion, 0.5)[0];
    assert!((mid.pos[0] - 1.0).abs() < 1e-5);
    assert!((mid.pos[2] + 2.0).abs() < 1e-5);
    assert!(mid.yaw < 1e-5 || (TAU - mid.yaw) < 1e-5);
    assert!((mid.half_width - 0.35).abs() < 1e-5);
    assert!((mid.height - 1.2).abs() < 1e-5);

    let clamped_low = &interpolate_actors(&motion, -2.0)[0];
    assert!((clamped_low.pos[0] - 0.0).abs() < 1e-5);
    let clamped_high = &interpolate_actors(&motion, 3.0)[0];
    assert!((clamped_high.pos[0] - 2.0).abs() < 1e-5);
}

fn at_three(id: u64) -> ActorRenderInstance {
    ActorRenderInstance {
        id,
        kind_name: "base:wanderer".into(),
        pos: [3.0, 0.0, 0.0],
        yaw: 0.0,
        tilt: [0.0; 2],
        half_width: 0.5,
        height: 1.5,
    }
}

#[test]
fn raycast_selects_closest_hit_and_respects_bounds() {
    let near = at_three(1);
    let far = ActorRenderInstance {
        id: 2,
        pos: [6.0, 0.0, 0.0],
        ..near.clone()
    };
    let hit = raycast_actors([0.0, 1.0, 0.0], [2.0, 0.0, 0.0], 10.0, &[far, near]).unwrap();
    assert_eq!(hit.id, 1);
    assert!((hit.distance - 2.5).abs() < 1e-5);
    assert!((hit.point[0] - 2.5).abs() < 1e-5);

    assert!(raycast_actors([0.0, 1.0, 0.0], [1.0, 0.0, 0.0], 2.0, &[at_three(3)]).is_none());
    assert!(raycast_actors([0.0, 1.0, 0.0], [-1.0, 0.0, 0.0], 10.0, &[at_three(4)]).is_none());
    assert!(raycast_actors([0.0, 1.0, 0.0], [0.0, 0.0, 0.0], 10.0, &[]).is_none());
    // Origin inside AABB returns distance 0.
    let inside = raycast_actors([3.0, 0.5, 0.0], [1.0, 0.0, 0.0], 5.0, &[at_three(5)]).unwrap();
    assert_eq!(inside.id, 5);
    assert!((inside.distance - 0.0).abs() < 1e-5);
}

#[test]
fn a_tipped_actor_is_hit_where_it_is_drawn() {
    // 躺倒的：头朝 +z，脚还在原处。
    let lying = ActorRenderInstance {
        id: 1,
        kind_name: "base:wanderer".into(),
        pos: [0.0, 5.0, 0.0],
        yaw: 0.0,
        tilt: [std::f32::consts::FRAC_PI_2, 0.0],
        half_width: 0.3,
        height: 1.8,
    };
    let lying = [lying];
    let down = |z| raycast_actors([0.0, 9.0, z], [0.0, -1.0, 0.0], 9.0, &lying);
    assert!(down(1.5).is_some());
    assert!(down(-1.5).is_none());
}

/// 准星打生物在世界尽头和原点一样准。
#[test]
fn a_ray_hits_the_same_far_from_the_origin() {
    let shot = |far: f64| {
        let mut a = at_three(1);
        a.pos = a.pos.map(|v| v + far);
        a.tilt = [0.3, 0.2];
        let eye = [far + 0.25, far + 0.75, far + 0.125];
        let hit = raycast_actors(eye, [1.0, 0.0, 0.0], 5.0, &[a]).expect("打得中");
        (hit.distance, hit.point.map(|v| v - far))
    };
    let (near, spot) = shot(0.0);
    for far in [99_999_990_000.0, -99_999_990_000.0] {
        let (distance, at) = shot(far);
        assert!((distance - near).abs() < 1e-3, "{distance} {near}");
        assert!((0..3).all(|i| (at[i] - spot[i]).abs() < 1e-3), "{at:?}");
    }
}
