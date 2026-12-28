//! 弹道、命中、步进一致性和远坐标。

mod common;

use common::*;
use mw_armor::ballistics::resolve_ballistic_hit;
use mw_armor::state::ArmorState;
use mw_armor::types::{CellInput, StripAxis};
use mw_armor::{compile_topology, ArmorBudgetConfig, ArmorTuning};
use mw_gunnery::*;

/// 对 `at` 处的本船开一炮打靶船，按给定的步进方式跑到结束。
fn shoot(at: [f64; 3], target: Ship, chunk: u64) -> Vec<Event> {
    let (ship, mut guns) = armed(at);
    let sea = Sea { level: -3 };
    guns.fire(TURRET, &ship).unwrap();
    let mut events = Vec::new();
    let mut now = 4000;
    while now < 20_000 {
        now = (now + chunk).min(20_000);
        events.extend(guns.advance_to(now, &sea, &[&target, &ship]));
    }
    events
}

fn target(x: f64) -> Ship {
    Ship::new(2, [x, 0.0, 0.0]).wall(0)
}

#[test]
fn any_step_size_gives_the_same_hit() {
    let mut moving = target(70.0);
    moving.velocity = [3.0, 0.0, 1.0];
    let once = shoot([0.0; 3], moving, 20_000);
    assert!(matches!(once[..], [Event::Hit { .. }]), "{once:?}");
    for chunk in [1, 7, 16, 50, 333] {
        let mut moving = target(70.0);
        moving.velocity = [3.0, 0.0, 1.0];
        assert_eq!(shoot([0.0; 3], moving, chunk), once, "chunk {chunk}");
    }
}

#[test]
fn a_one_block_wall_stops_the_shell() {
    let events = shoot([0.0; 3], target(60.0), 50);
    let [Event::Hit {
        cell, face, hull, ..
    }] = events[..]
    else {
        panic!("{events:?}");
    };
    assert_eq!((hull, cell[0], face), (HullId(2), 0, [-1, 0, 0]));
}

#[test]
fn a_short_shot_sinks_before_the_hull_behind_it() {
    let events = shoot([0.0; 3], target(5000.0), 1000);
    let [Event::Splash { at, .. }, Event::Sunk { .. }] = events[..] else {
        panic!("{events:?}");
    };
    assert_eq!(at.cell[1], -3, "{at:?}");
    assert!(at.cell[0] > 50 && at.cell[0] < 200, "{at:?}");
}

#[test]
fn far_from_the_origin_nothing_changes() {
    const FAR: f64 = 100_000_000_000.0;
    let near = shoot([0.5, 0.0, 0.5], Ship::new(2, [90.5, 0.0, 0.5]).wall(0), 50);
    let far = shoot(
        [FAR + 0.5, 0.0, -FAR + 0.5],
        Ship::new(2, [FAR + 90.5, 0.0, -FAR + 0.5]).wall(0),
        50,
    );
    let (
        [Event::Hit {
            cell: a,
            impact: ia,
            at: pa,
            ..
        }],
        [Event::Hit {
            cell: b,
            impact: ib,
            at: pb,
            ..
        }],
    ) = (&near[..], &far[..])
    else {
        panic!("{near:?} {far:?}");
    };
    assert_eq!((a, ia), (b, ib));
    assert_eq!(pa.off, pb.off);
    assert_eq!(pb.cell[0] - pa.cell[0], FAR as i64);
}

#[test]
fn armor_rules_agree_on_the_struck_cell() {
    let ship = target(80.0);
    let events = shoot([0.0; 3], target(80.0), 50);
    let [Event::Hit { cell, impact, .. }] = events[..] else {
        panic!("{events:?}");
    };
    let armor_def = mw_physics::ArmorMaterialDef::baseline_steel();
    let plates: Vec<CellInput> = ship
        .cells
        .iter()
        .map(|c| CellInput {
            cell: *c,
            material: mw_physics::MaterialId::new("base:iron_block").unwrap(),
            axis: StripAxis::Z,
            plate_normal: [1, 0, 0],
            thickness: 0.25,
            armor_def,
        })
        .collect();
    let topology = compile_topology(&plates, &ArmorBudgetConfig::default()).unwrap();
    let hit = resolve_ballistic_hit(
        &impact,
        [0.5, 0.0, 0.5],
        &topology,
        &ArmorState::default(),
        &ArmorTuning::default(),
    )
    .unwrap();
    assert_eq!(hit.cell, cell);
    assert!(hit.penetrated && !hit.ricochet, "{hit:?}");
}

#[test]
fn an_armor_piercing_shell_hits_below_the_waterline() {
    let (ship, mut guns) = armed([0.0; 3]);
    let target = target(66.0);
    let sea = Sea { level: 0 };
    guns.fire(TURRET, &ship).unwrap();
    let events = guns.advance_to(20_000, &sea, &[&target, &ship]);
    let [Event::Splash { .. }, Event::Hit { cell, impact, .. }] = events[..] else {
        panic!("{events:?}");
    };
    assert!(cell[1] < 0, "{cell:?}");
    let full = Caliber::Light.spec().base_speed;
    assert!(impact.penetration > 0.0);
    assert!(impact.penetration < (full / 90.0) as f32 * LIGHT_AP.spec().penetration);
}

#[test]
fn high_explosive_bursts_on_the_surface() {
    let he = Round {
        caliber: Caliber::Light,
        ammo: Ammo::He,
    };
    let (ship, mut guns) = armed([0.0; 3]);
    let sea = Sea { level: 0 };
    guns.unload(TURRET).unwrap();
    guns.supply(ship.id(), he, 1);
    guns.load(TURRET, Ammo::He).unwrap();
    guns.advance_to(8000, &sea, &[&ship]);
    guns.fire(TURRET, &ship).unwrap();
    let events = guns.advance_to(20_000, &sea, &[&target(66.0), &ship]);
    assert!(matches!(events[..], [Event::Splash { .. }]), "{events:?}");
    assert_eq!(guns.tally(he).spent, 1);
}
