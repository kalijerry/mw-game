//! 合并事件与唤醒、速度牵引磁吸（含满包不吸附）以及确定性散射幅度差异测试。

use mw_coord::Coord;
use mw_drops::{DropLocation, Drops, Field, FLAG_MERGED, FLAG_SLEEPING};

const DT: f32 = 1.0 / 120.0;

struct Flat;

impl Field for Flat {
    fn solid(&self, c: [Coord; 3]) -> bool {
        c[1] < 0
    }
    fn wet(&self, _: [Coord; 3]) -> bool {
        false
    }
    fn flow(&self, _: [Coord; 3]) -> [f32; 2] {
        [0.0; 2]
    }
}

fn stack_64(_: u32) -> u32 {
    64
}

fn sleep_on_floor(d: &mut Drops, id: u64) {
    for _ in 0..60 {
        d.tick(DT, &Flat, &stack_64);
        if (d.motion_state(id).flags & FLAG_SLEEPING) != 0 {
            return;
        }
    }
    panic!("drop {id} did not enter sleep state");
}

#[test]
fn merge_emits_event_sets_flag_and_wakes_survivor() {
    let mut d = Drops::new();
    let survivor = d.spawn([0.5, 0.125, 0.5], [0.0; 3], 1, 10, 0.0).unwrap();
    sleep_on_floor(&mut d, survivor);
    assert_ne!(d.motion_state(survivor).flags & FLAG_SLEEPING, 0);

    let absorbed = d.spawn([0.65, 0.125, 0.5], [0.0; 3], 1, 7, 0.0).unwrap();
    d.tick(DT, &Flat, &stack_64);

    let merged = d.drain_merged();
    assert_eq!(merged.len(), 1);
    assert_eq!(merged[0].survivor_id, survivor);
    assert_eq!(merged[0].absorbed_id, absorbed);
    assert_eq!(merged[0].item, 1);
    assert_eq!(merged[0].count, 7);
    assert!(d.drain_merged().is_empty());

    assert_eq!(d.get(survivor).unwrap().count, 17);
    assert!(d.get(absorbed).is_none());
    let state = d.motion_state(survivor);
    assert_ne!(state.flags & FLAG_MERGED, 0);
    assert_eq!(state.flags & FLAG_SLEEPING, 0);
    assert_eq!(state.rest_steps, 0);

    d.clear_step_pulses();
    assert_eq!(d.motion_state(survivor).flags & FLAG_MERGED, 0);
}

#[test]
fn partial_merge_records_transferred_count_and_keeps_remainder() {
    let mut d = Drops::new();
    let survivor = d.spawn([0.5, 0.2, 0.5], [0.0; 3], 2, 45, 0.0).unwrap();
    let other = d.spawn([0.6, 0.2, 0.5], [0.0; 3], 2, 45, 0.0).unwrap();
    d.tick(DT, &Flat, &stack_64);

    let merged = d.drain_merged();
    assert_eq!(merged.len(), 1);
    assert_eq!(merged[0].survivor_id, survivor);
    assert_eq!(merged[0].absorbed_id, other);
    assert_eq!(merged[0].count, 19);
    assert_eq!(d.get(survivor).unwrap().count, 64);
    assert_eq!(d.get(other).unwrap().count, 26);
    assert_ne!(d.motion_state(survivor).flags & FLAG_MERGED, 0);
}

#[test]
fn attract_vel_in_respects_full_bag_and_wakes_on_accept() {
    let loc = DropLocation::overworld();
    let player = [0.5, 0.825, 0.5];
    let mut d = Drops::new();
    let id = d.spawn([1.5, 0.125, 0.5], [0.0; 3], 1, 1, 0.0).unwrap();
    sleep_on_floor(&mut d, id);
    let before = *d.get(id).unwrap();
    let before_state = d.motion_state(id);

    for _ in 0..60 {
        d.attract_vel_in(&loc, player, DT, &|_, _, _| false);
        d.tick(DT, &Flat, &stack_64);
    }
    assert_eq!(d.get(id).unwrap().pos, before.pos);
    assert_eq!(d.get(id).unwrap().vel, before.vel);
    assert_eq!(d.motion_state(id), before_state);

    d.attract_vel_in(&loc, player, DT, &|_, _, _| true);
    let pulled = d.get(id).unwrap();
    assert_eq!(pulled.pos, before.pos, "速度牵引不直接瞬移位置");
    assert!(
        pulled.vel[0] < -0.1 && pulled.vel[1] > 0.1,
        "{:?}",
        pulled.vel
    );
    assert_eq!(d.motion_state(id).flags & FLAG_SLEEPING, 0);
    assert_eq!(d.motion_state(id).rest_steps, 0);

    for _ in 0..120 {
        d.attract_vel_in(&loc, player, DT, &|_, _, _| true);
        d.tick(DT, &Flat, &stack_64);
        if !d.pickup_in(&loc, player, &mut |_, _| 0).is_empty() {
            return;
        }
    }
    panic!("drop was not pulled into pickup range");
}

#[test]
fn attract_vel_in_accelerates_nearer_drops_and_isolates_spaces() {
    let overworld = DropLocation::overworld();
    let deck = DropLocation::in_space("base:overworld", 42);
    let player = [0.5, 0.2, 0.5];
    let mut d = Drops::new();
    let near = d
        .spawn_with_in(overworld.clone(), [1.1, 0.2, 0.5], [0.0; 3], 1, 0, 1, 0.0)
        .unwrap();
    let far = d
        .spawn_with_in(overworld.clone(), [2.1, 0.2, 0.5], [0.0; 3], 1, 0, 1, 0.0)
        .unwrap();
    let cooling = d
        .spawn_with_in(overworld.clone(), [1.1, 0.2, 0.5], [0.0; 3], 1, 0, 1, 0.5)
        .unwrap();
    let other_space = d
        .spawn_with_in(deck, [1.1, 0.2, 0.5], [0.0; 3], 1, 0, 1, 0.0)
        .unwrap();

    d.attract_vel_in(&overworld, player, 0.05, &|_, _, _| true);
    let near_speed = -d.get(near).unwrap().vel[0];
    let far_speed = -d.get(far).unwrap().vel[0];
    assert!(
        near_speed > far_speed && far_speed > 0.0,
        "near={near_speed}, far={far_speed}"
    );
    assert_eq!(d.get(cooling).unwrap().vel, [0.0; 3]);
    assert_eq!(d.get(other_space).unwrap().vel, [0.0; 3]);
}

#[test]
fn scatter_produces_deterministic_radial_and_vertical_variance() {
    let make = |loc: Option<DropLocation>| {
        let mut d = Drops::new();
        match loc {
            Some(l) => d.scatter_with_in(l, [0.5, 1.0, 0.5], 3, 7, 300, 64, 0.4),
            None => d.scatter([0.5, 1.0, 0.5], 3, 300, 64, 0.4),
        }
        let vels: Vec<[f32; 3]> = d.iter().map(|it| it.vel).collect();
        (vels, d)
    };
    let (a, _) = make(None);
    let (b, _) = make(None);
    assert_eq!(a, b);
    assert_eq!(a.len(), 5);

    let deck = DropLocation::in_space("base:overworld", 11);
    let (c, dc) = make(Some(deck.clone()));
    assert_eq!(a, c);
    assert!(dc.iter().all(|it| dc.location_of(it.id) == deck));

    let radii: Vec<f32> = a.iter().map(|v| v[0].hypot(v[2])).collect();
    let heights: Vec<f32> = a.iter().map(|v| v[1]).collect();
    assert!(
        radii.iter().any(|&r| (r - radii[0]).abs() > 1e-3),
        "expected radial variance: {radii:?}"
    );
    assert!(
        heights.iter().any(|&y| (y - heights[0]).abs() > 1e-3),
        "expected vertical variance: {heights:?}"
    );
}
