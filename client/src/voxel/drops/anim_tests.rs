//! [`DropAnimator`] 单元测试：帧率无关性、六类状态、粒子提示、大坐标精度与淘汰。

use super::*;

fn drop_input(id: u64, pos: [f64; 3], vel: [f32; 3], age: f32, flags: u8) -> DropVisualInput {
    DropVisualInput {
        id,
        pos,
        vel,
        age,
        flags,
        impact_speed: 0.0,
        shape: DropShape::Cube {
            tiles: [1, 2, 3, 4, 5, 6],
        },
        copies: 2,
        item_id: 12,
        block_light: 8,
        sky_light: 220,
    }
}

fn collected_ev(
    id: u64,
    collector_id: u64,
    is_local_collector: bool,
    from_pos: [f64; 3],
    shape: DropShape,
) -> DropVisualEvent {
    DropVisualEvent::Collected {
        id,
        collector_id,
        is_local_collector,
        from_pos,
        shape,
        copies: 1,
        item_id: 3,
        block_light: 12,
        sky_light: 240,
    }
}

fn no_target(_: u64, _: bool) -> Option<[f64; 3]> {
    None
}

fn step_many(
    anim: &mut DropAnimator,
    input: &DropVisualInput,
    frames: usize,
    dt: f32,
) -> DropAnimOutput {
    let mut last = DropAnimOutput::default();
    for _ in 0..frames {
        last = anim.step(&[*input], &[], dt, no_target);
    }
    last
}

#[test]
fn fps_independent_tumble_squash_and_hover() {
    let run = |fps: usize| {
        let dt = 1.0 / fps as f32;
        let mut anim = DropAnimator::new();
        let air = drop_input(7, [2.5, 66.0, 3.5], [1.5, -2.5, -0.5], 0.0, 0);
        let air_out = step_many(&mut anim, &air, fps / 5, dt);
        let mut ground = drop_input(
            7,
            [2.5, 64.0, 3.5],
            [0.0; 3],
            0.2,
            drop_flags::ON_GROUND | drop_flags::BOUNCED,
        );
        ground.impact_speed = 4.0;
        let hit_out = anim.step(&[ground], &[], dt, no_target);
        ground.flags = drop_flags::ON_GROUND;
        let settled = step_many(&mut anim, &ground, fps / 2 - 1, dt);
        (air_out.poses[0], hit_out.poses[0], settled.poses[0])
    };
    let (a60, h60, s60) = run(60);
    let (a120, h120, s120) = run(120);
    let (a240, _, s240) = run(240);
    assert!(a60.rot.angle_between(a120.rot) < 1e-3 && a60.rot.angle_between(a240.rot) < 1e-3);
    assert_eq!(a60.lift, 0.0);
    assert!(h60.rot.angle_between(h120.rot) < 5e-2);
    assert!((s60.lift - s120.lift).abs() < 1e-4 && (s60.lift - s240.lift).abs() < 1e-4);
    assert!(s60.rot.angle_between(s120.rot) < 1e-3 && s60.rot.angle_between(s240.rot) < 1e-3);
    for i in 0..3 {
        assert!((s60.scale[i] - s120.scale[i]).abs() < 1e-4 && (s60.scale[i] - 1.0).abs() < 1e-4);
    }
}

#[test]
fn landing_triggers_squash_dust_and_rights_within_250ms() {
    let mut anim = DropAnimator::new();
    let air = drop_input(11, [0.5, 65.5, 0.5], [0.0, -5.0, 0.0], 0.0, 0);
    let first = anim.step(&[air], &[], 1.0 / 60.0, no_target);
    assert!(first.cues.is_empty());
    let after_air = step_many(&mut anim, &air, 10, 1.0 / 60.0).poses[0];
    assert!(first.poses[0].rot.angle_between(after_air.rot) > 0.2);

    let mut land = drop_input(11, [0.5, 64.0, 0.5], [0.0; 3], 0.2, drop_flags::ON_GROUND);
    land.impact_speed = 4.5;
    let impact = anim.step(&[land], &[], 0.0, no_target);
    let s = impact.poses[0].scale;
    assert!(s[0] > 1.05 && s[1] < 0.9 && s[2] > 1.05, "scale={s:?}");
    assert!(matches!(
        impact.cues.as_slice(),
        [DropFxCue::LandingDust { pos, strength, tile: 3 }] if pos[1] == 64.0 && *strength > 0.4
    ));

    let settled = step_many(&mut anim, &land, 15, 1.0 / 60.0).poses[0];
    for c in settled.scale {
        assert!((c - 1.0).abs() < 0.01, "scale={:?}", settled.scale);
    }
    assert!((settled.rot * glam::Vec3::Y).dot(glam::Vec3::Y) > 0.999);
    assert!(settled.lift > 0.05);
}

#[test]
fn fluid_sway_is_slower_and_tilts_gently() {
    let (mut land_anim, mut fluid_anim) = (DropAnimator::new(), DropAnimator::new());
    let land = drop_input(5, [1.0, 64.0, 1.0], [0.0; 3], 0.0, drop_flags::ON_GROUND);
    let fluid = drop_input(
        5,
        [1.0, 62.5, 1.0],
        [0.1, -0.2, 0.0],
        0.0,
        drop_flags::IN_FLUID,
    );
    let p_land = step_many(&mut land_anim, &land, 30, 1.0 / 60.0).poses[0];
    let mut p_fluid = p_land;
    let mut min_tilt = 1.0_f32;
    for k in 0..60 {
        let p = fluid_anim.step(&[fluid], &[], 1.0 / 60.0, no_target).poses[0];
        min_tilt = min_tilt.min((p.rot * glam::Vec3::Y).dot(glam::Vec3::Y));
        if k == 29 {
            p_fluid = p;
        }
    }
    assert!(min_tilt < 0.995 && min_tilt > 0.9, "min_tilt={min_tilt}");
    let land_yaw = p_land.rot.to_euler(glam::EulerRot::YXZ).0.abs();
    let fluid_yaw = p_fluid.rot.to_euler(glam::EulerRot::YXZ).0.abs();
    assert!(fluid_yaw < land_yaw);
}

#[test]
fn collected_ghost_arcs_into_target_and_shrinks_when_none() {
    let mut anim = DropAnimator::new();
    let target = [4.0_f64, 65.2, 8.0];
    let ev = collected_ev(
        21,
        99,
        true,
        [2.0, 64.0, 8.0],
        DropShape::Sprite { tile: 7 },
    );
    let start = anim.step(&[], &[ev], 0.0, |id, local| {
        assert_eq!((id, local), (99, true));
        Some(target)
    });
    assert!(matches!(
        start.cues.as_slice(),
        [DropFxCue::PickupSparkle { tile: 7, .. }]
    ));
    assert_eq!(start.poses[0].pos, [2.0, 64.0, 8.0]);
    let mid = anim.step(&[], &[], 0.09, |_, _| Some(target)).poses[0];
    assert!(mid.pos[0] > 2.4 && mid.pos[0] < target[0] && mid.pos[1] > 64.4);
    assert!(mid.scale[0] < 0.9 && mid.shadow_alpha < start.poses[0].shadow_alpha);
    assert!(anim
        .step(&[], &[], 0.09, |_, _| Some(target))
        .poses
        .is_empty());
    assert_eq!(anim.counts().1, 0);

    let shrink = collected_ev(
        22,
        0,
        false,
        [1.0, 64.0, 1.0],
        DropShape::Sprite { tile: 8 },
    );
    let s0 = anim.step(&[], &[shrink], 0.0, no_target).poses[0];
    let s1 = anim.step(&[], &[], 0.12, no_target).poses[0];
    assert_eq!(s1.pos, s0.pos);
    assert!(s1.scale[0] < 0.6 && s1.shadow_alpha < s0.shadow_alpha);
    assert!(anim.step(&[], &[], 0.06, no_target).poses.is_empty());
}

#[test]
fn merged_event_pulses_survivor_and_drops_absorbed() {
    let mut anim = DropAnimator::new();
    let survivor = drop_input(30, [1.5, 64.0, 2.5], [0.0; 3], 0.0, drop_flags::ON_GROUND);
    let absorbed = drop_input(31, [1.6, 64.0, 2.5], [0.0; 3], 0.0, drop_flags::ON_GROUND);
    let _ = anim.step(&[survivor, absorbed], &[], 1.0 / 60.0, no_target);
    let ev = DropVisualEvent::Merged {
        survivor_id: 30,
        absorbed_id: 31,
        pos: [1.5, 64.0, 2.5],
    };
    let out = anim.step(&[survivor, absorbed], &[ev], 0.06, no_target);
    assert_eq!(out.poses.len(), 1);
    assert_eq!(out.poses[0].id, 30);
    assert!(out.poses[0].scale[0] > 1.15);
    assert!(matches!(
        out.cues.as_slice(),
        [DropFxCue::MergePop { pos }] if *pos == [1.5, 64.0, 2.5]
    ));
    let done = anim.step(&[survivor], &[], 0.12, no_target);
    assert!((done.poses[0].scale[0] - 1.0).abs() < 1e-4);
}

#[test]
fn shadow_attenuates_with_height_and_tracks_ground_during_hop() {
    let mut anim = DropAnimator::new();
    let low = drop_input(40, [0.0, 64.0, 0.0], [0.0; 3], 0.0, drop_flags::ON_GROUND);
    let hop = drop_input(40, [0.0, 65.5, 0.0], [0.0, 1.0, 0.0], 0.1, 0);
    let high = drop_input(40, [0.0, 68.0, 0.0], [0.0, 0.5, 0.0], 0.2, 0);
    let p_low = anim.step(&[low], &[], 1.0 / 60.0, no_target).poses[0];
    let p_hop = anim.step(&[hop], &[], 1.0 / 60.0, no_target).poses[0];
    let p_high = anim.step(&[high], &[], 1.0 / 60.0, no_target).poses[0];
    assert_eq!(p_hop.ground_y, 64.0);
    assert!(p_low.shadow_alpha > p_hop.shadow_alpha && p_hop.shadow_alpha > p_high.shadow_alpha);
    assert_eq!(p_high.shadow_alpha, 0.0);
}

#[test]
fn far_coordinates_keep_f64_precision_without_jitter() {
    const FAR: f64 = 99_999_989_760.0;
    let origin = [FAR + 0.25, 64.5, -FAR - 0.75];
    let target = [FAR + 1.5, 65.7, -FAR + 0.25];
    let mut anim = DropAnimator::new();
    let ev = collected_ev(50, 1, true, origin, DropShape::Cube { tiles: [2; 6] });
    let s0 = anim.step(&[], &[ev], 0.0, |_, _| Some(target)).poses[0];
    assert_eq!((s0.pos, s0.ground_y), (origin, 64.5));
    let s1 = anim.step(&[], &[], 0.09, |_, _| Some(target)).poses[0];
    assert!(((s1.pos[0] - origin[0]) - 0.3125).abs() < 1e-4);
    assert!(((s1.pos[2] - origin[2]) - 0.25).abs() < 1e-4);
    let rest = drop_input(51, origin, [0.0; 3], 0.0, drop_flags::ON_GROUND);
    let pose = anim.step(&[rest], &[], 1.0 / 60.0, no_target).poses[0];
    assert_eq!((pose.pos, pose.ground_y), (origin, 64.5));
}

#[test]
fn stale_tracks_are_evicted_after_ttl_but_not_while_paused() {
    let mut anim = DropAnimator::new();
    let d = drop_input(60, [0.0, 64.0, 0.0], [0.0; 3], 0.0, drop_flags::ON_GROUND);
    let _ = anim.step(&[d], &[], 1.0 / 60.0, no_target);
    assert_eq!(anim.counts(), (1, 0));
    for _ in 0..700 {
        let _ = anim.step(&[], &[], 0.0, no_target);
    }
    assert_eq!(anim.counts(), (1, 0));
    for _ in 0..22 {
        let _ = anim.step(&[], &[], 0.5, no_target);
    }
    assert_eq!(anim.counts(), (0, 0));
}

#[test]
fn bounced_flag_edge_triggers_and_clear_resets() {
    let mut anim = DropAnimator::new();
    let flags = drop_flags::ON_GROUND | drop_flags::BOUNCED | drop_flags::MERGED;
    let mut d = drop_input(70, [0.0, 64.0, 0.0], [0.0; 3], 0.0, flags);
    d.impact_speed = 3.0;
    assert_eq!(anim.step(&[d], &[], 1.0 / 60.0, no_target).cues.len(), 2);
    assert!(anim.step(&[d], &[], 1.0 / 60.0, no_target).cues.is_empty());
    d.flags = drop_flags::ON_GROUND;
    let _ = anim.step(&[d], &[], 1.0 / 60.0, no_target);
    d.flags = drop_flags::ON_GROUND | drop_flags::BOUNCED;
    assert!(matches!(
        anim.step(&[d], &[], 1.0 / 60.0, no_target).cues.as_slice(),
        [DropFxCue::LandingDust { .. }]
    ));
    let ev = collected_ev(71, 1, true, [0.0, 64.0, 0.0], DropShape::Sprite { tile: 1 });
    let _ = anim.step(&[], &[ev], 0.01, no_target);
    assert_eq!(anim.counts(), (1, 1));
    anim.clear();
    assert_eq!(anim.counts(), (0, 0));
}
