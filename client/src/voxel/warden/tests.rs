//! 动作推断和网格。

use super::{warden_mesh, WardenAction, WardenSight, WardenTracker};

const FAR: [f64; 3] = [40., 65., 40.];
const DT: f32 = 1. / 20.;

fn sight(y: f64, hurt: f32) -> WardenSight {
    WardenSight {
        id: 7,
        feet: [0., y, 0.],
        yaw: 0.,
        grounded: y < 65.5,
        hurt,
        light: [0, 255],
    }
}

/// 沿 `heights` 逐帧走，返回最后一帧的动作。
fn follow(tracker: &mut WardenTracker, heights: impl IntoIterator<Item = f64>) -> WardenAction {
    let mut last = WardenAction::Ground;
    for y in heights {
        let draws = tracker.update(DT, &[sight(y, 0.)], true, FAR, [0; 6]);
        last = draws[0].pose.action;
    }
    last
}

#[test]
fn height_changes_pick_takeoff_hover_and_landing() {
    let mut t = WardenTracker::default();
    assert_eq!(follow(&mut t, [65., 65.]), WardenAction::Ground);
    let up = (1..=20).map(|i| 65. + f64::from(i) * 0.3);
    assert_eq!(follow(&mut t, up), WardenAction::Takeoff);
    assert_eq!(follow(&mut t, [71.; 60]), WardenAction::Hover);
    let down = (1..=10).map(|i| 71. - f64::from(i) * 0.3);
    assert_eq!(follow(&mut t, down), WardenAction::Land);
    let rest = (1..=10).map(|i| (68. - f64::from(i) * 0.3).max(65.));
    assert_eq!(follow(&mut t, rest), WardenAction::Land);
    assert_eq!(follow(&mut t, [65.; 60]), WardenAction::Ground);
}

#[test]
fn a_fast_rush_in_the_air_is_an_attack() {
    let mut t = WardenTracker::default();
    let mut last = WardenAction::Ground;
    for i in 0..20 {
        let mut s = sight(70., 0.);
        s.feet[0] = f64::from(i) * 0.9;
        last = t.update(DT, &[s], false, FAR, [0; 6])[0].pose.action;
    }
    assert_eq!(last, WardenAction::Attack);
}

#[test]
fn only_a_freshly_hit_warden_falls_over_when_it_vanishes() {
    let mut t = WardenTracker::default();
    follow(&mut t, [65.; 3]);
    assert!(t.update(DT, &[], false, FAR, [0; 6]).is_empty());
    follow(&mut t, [65.; 3]);
    let hit = t.update(DT, &[sight(65., 1.)], false, FAR, [0; 6]);
    assert_eq!(hit[0].pose.action, WardenAction::Hurt);
    let gone = t.update(DT, &[], false, FAR, [0; 6]);
    assert_eq!(gone[0].pose.action, WardenAction::Die);
    for _ in 0..100 {
        t.update(DT, &[], false, FAR, [0; 6]);
    }
    assert!(t.update(DT, &[], false, FAR, [0; 6]).is_empty());
}

#[test]
fn the_shield_adds_boxes_and_the_mesh_stands_over_its_feet() {
    let mut t = WardenTracker::default();
    let shielded = t.update(0., &[sight(65., 0.)], true, FAR, [0; 6]);
    let bare = t.update(0., &[sight(65., 0.)], false, FAR, [0; 6]);
    let (with, without) = (warden_mesh(&shielded[0], 1), warden_mesh(&bare[0], 1));
    assert!(with.opaque.vertices.len() > without.opaque.vertices.len());
    let feet_y = 65. - (with.key[1] * i64::from(crate::voxel::CHUNK)) as f32;
    let top = without
        .opaque
        .vertices
        .iter()
        .map(|v| v.pos[1])
        .fold(0., f32::max);
    assert!(top - feet_y > 2.5 && top - feet_y < 7., "{}", top - feet_y);
}
