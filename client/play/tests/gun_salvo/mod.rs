//! 确认出膛、近射、齐射和退弹的表现。

use super::{scene, FrameInput, Shot, Strike};

#[test]
fn only_a_matching_new_round_can_light_a_muzzle() {
    let (mut game, mut frame) = scene();
    let ear = [8., 18., 5.];
    let input = FrameInput::default();
    frame.step += 1;
    frame.turrets[0].breech = 1;
    game.apply_guns(frame.clone());
    frame.step += 1;
    frame.turrets[0].breech = 0;
    game.apply_guns(frame.clone());
    game.frame(&input, 0.05);
    assert!(game.vehicle_pieces(1).is_empty(), "退弹不喷火");
    assert_eq!(game.take_naval_sounds(ear).count(), 0);

    frame.step += 1;
    frame.turrets[0].breech = 1;
    game.apply_guns(frame.clone());
    frame.step += 1;
    frame.turrets[0].breech = 0;
    let pose = game.vehicle_pose(game.vehicles()[0]).unwrap();
    let launch = frame.turrets[0].launch(pose).unwrap();
    let muzzle = launch.at.from_origin([0.; 3]);
    // 近射的在飞快照被跳过，只收到落点。
    frame.events.push(Strike {
        id: 9,
        step: frame.step,
        at: [muzzle[0], muzzle[1], muzzle[2] - 10.],
        kind: 1,
        space: 0,
    });
    game.apply_guns(frame.clone());
    game.frame(&input, 0.);
    game.apply_guns(frame);
    game.frame(&input, 0.05);
    let voices: Vec<_> = game.take_naval_sounds(ear).collect();
    assert_eq!(voices.len(), 2);
    assert_eq!((voices[0].0, voices[0].1), ("base:naval_fire", muzzle));
    assert_eq!(voices[1].0, "base:naval_impact");
    let effects = game.vehicle_pieces(2);
    assert!(!effects.is_empty());
    assert!(effects.iter().all(|m| m.opaque.is_valid()));
    for _ in 0..32 {
        game.frame(&input, 0.05);
    }
    assert!(game.vehicle_pieces(3).is_empty());
    assert_eq!(game.take_naval_sounds(ear).count(), 0);
}

#[test]
fn salvo_lights_both_guns_but_only_sounds_the_nearest() {
    let (mut g, mut frame) = scene();
    let pose = g.vehicle_pose(g.vehicles()[0]).unwrap();
    frame.turrets[0].breech = 1;
    let mut other = frame.turrets[0];
    other.ring[0] += 5;
    frame.turrets.push(other);
    g.apply_guns(frame.clone());
    frame.step += 1;
    let mut ends = Vec::new();
    for (n, gun) in frame.turrets.iter_mut().enumerate() {
        gun.breech = 0;
        let shot = gun.launch(pose).unwrap();
        let at = shot.at.from_origin([0.; 3]);
        ends.push(glam::DVec3::from(at));
        frame.shells.push(Shot {
            id: n as u64 + 1,
            at,
            velocity: shot.velocity,
            heavy: false,
        });
    }
    g.apply_guns(frame);
    g.frame(&FrameInput::default(), 0.05);
    let ear = ends[1].to_array();
    let heard: Vec<_> = g.take_naval_sounds(ear).collect();
    assert_eq!(heard, [("base:naval_fire", ear, 0.68)]);
    let parts = g.vehicle_pieces(1);
    for at in ends {
        // 炮弹和拖尾只有六个盒子；必须另有侧向喷焰。
        let count = parts
            .iter()
            .flat_map(|m| {
                let origin = glam::DVec3::from(m.origin());
                m.opaque
                    .vertices
                    .iter()
                    .map(move |v| origin + glam::Vec3::from(v.pos).as_dvec3())
            })
            .filter(|p| p.distance(at) < 2.)
            .count();
        assert!(count > 6 * 24, "炮口附近缺少喷焰：{at:?}");
    }
}
