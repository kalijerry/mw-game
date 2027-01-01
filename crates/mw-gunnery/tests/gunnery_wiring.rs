//! Cross-module wiring tests for turret mounts, ballistics, terrain, and ammo accounting.

mod common;

use common::*;
use mw_coord::Coord;
use mw_gunnery::*;
use std::collections::BTreeSet;

struct SolidWall(Coord, Coord);
impl Terrain for SolidWall {
    fn medium(&self, cell: [Coord; 3]) -> Medium {
        if cell[0] >= self.0 {
            Medium::Solid
        } else if cell[1] < self.1 {
            Medium::Water
        } else {
            Medium::Air
        }
    }
}

struct SpinShip {
    id: u64,
    pose: Pose,
    cells: BTreeSet<[i32; 3]>,
}
impl Hull for SpinShip {
    fn id(&self) -> HullId {
        HullId(self.id)
    }
    fn pose(&self, _step: u64) -> Pose {
        self.pose
    }
    fn bounds(&self) -> ([i32; 3], [i32; 3]) {
        let (mut lo, mut hi) = ([i32::MAX; 3], [i32::MIN; 3]);
        for c in &self.cells {
            for a in 0..3 {
                lo[a] = lo[a].min(c[a]);
                hi[a] = hi[a].max(c[a] + 1);
            }
        }
        (lo, hi)
    }
    fn solid(&self, cell: [i32; 3]) -> bool {
        self.cells.contains(&cell)
    }
}

fn check_tally(guns: &Gunnery, round: Round) -> Tally {
    let t = guns.tally(round);
    assert_eq!(
        t.supplied,
        t.stocked + t.chambered + t.flying + t.spent + t.lost
    );
    t
}

fn directional_parts(caliber: Caliber, facing: Facing, barrel: i32) -> Vec<Part> {
    let [dx, dz] = match facing {
        Facing::PosX => [1, 0],
        Facing::PosZ => [0, 1],
        Facing::NegX => [-1, 0],
        Facing::NegZ => [0, -1],
    };
    let mk = |kind, cell| Part {
        kind,
        caliber,
        cell,
    };
    let mut out = vec![
        mk(PartKind::Ring, [0, 1, 0]),
        mk(PartKind::Loader, [0, 0, 0]),
    ];
    out.extend((1..=barrel).map(|k| mk(PartKind::Barrel, [dx * k, 2, dz * k])));
    out
}

#[test]
fn preview_launch_and_flight_step_match_live_shell() {
    let built = Mount::assemble(&parts(Caliber::Light, 3)).unwrap();
    let preview = Mount::preview(Caliber::Light, Facing::PosX, 3).unwrap();
    assert!(Mount::preview(Caliber::Light, Facing::PosX, 1).is_none());
    assert!(Mount::preview(Caliber::Light, Facing::PosX, 6).is_none());
    assert_eq!(built.muzzle_speed(), preview.muzzle_speed());
    assert_eq!(built.reach(), preview.reach());

    let (ship, mut guns) = armed([0.0; 3]);
    guns.aim(TURRET, 20 * DEGREE, 12 * DEGREE).unwrap();
    let sea = Sea { level: -1000 };
    guns.advance_to(4500, &sea, &[&ship]);
    let t = guns.turret(TURRET).unwrap();
    let mut preview_pose = ship.pose(guns.step());
    preview_pose.at[1] += 1.0; // common::parts places Ring at [0, 1, 0]; preview uses [0, 0, 0].
    let mut expected = preview.launch(preview_pose, t.yaw, t.pitch);
    let shell_id = guns.fire(TURRET, &ship).unwrap();
    let (live_id, round, live_flight) = guns.shells().next().unwrap();
    assert_eq!((live_id, round), (shell_id, LIGHT_AP));
    assert_eq!(live_flight, expected);

    for _ in 0..24 {
        expected.step(Caliber::Light.spec().drag);
    }
    guns.advance_to(4700, &sea, &[&ship]);
    assert_eq!(guns.shells().next().unwrap().2, expected);
}

#[test]
fn heavy_limits_reject_out_of_arc_without_mutating_goals() {
    let ship = Ship::new(1, [0.0; 3]);
    let sea = Sea { level: -1000 };
    let heavy_ap = Round {
        caliber: Caliber::Heavy,
        ammo: Ammo::Ap,
    };
    let mount = Mount::assemble(&parts(Caliber::Heavy, 6)).unwrap();
    let spec = Caliber::Heavy.spec();
    let mut guns = Gunnery::new();
    guns.add_turret(TURRET, ship.id(), mount).unwrap();
    assert_eq!(
        guns.add_turret(TURRET, ship.id(), mount),
        Err(CommandError::Taken)
    );
    assert_eq!(
        guns.fire(TURRET, &Ship::new(9, [0.0; 3])),
        Err(FireError::WrongHull)
    );
    assert_eq!(guns.aim(TurretId(99), 0, 0), Err(CommandError::NoTurret));
    assert_eq!(
        guns.remove_turret(TurretId(99)),
        Err(CommandError::NoTurret)
    );

    guns.aim(TURRET, spec.half_arc, spec.max_pitch).unwrap();
    for (y, p) in [
        (spec.half_arc + 1, 0),
        (-spec.half_arc - 1, 0),
        (0, spec.max_pitch + 1),
        (0, spec.min_pitch - 1),
    ] {
        assert_eq!(guns.aim(TURRET, y, p), Err(CommandError::OutOfArc));
        let t = guns.turret(TURRET).unwrap();
        assert_eq!((t.goal_yaw, t.goal_pitch), (spec.half_arc, spec.max_pitch));
    }

    guns.supply(ship.id(), heavy_ap, 1);
    guns.load(TURRET, Ammo::Ap).unwrap();
    assert!(guns.advance_to(11_990, &sea, &[&ship]).is_empty());
    assert_eq!(
        guns.advance_to(12_000, &sea, &[&ship]),
        [Event::Loaded { turret: TURRET }]
    );
    guns.remove_turret(TURRET).unwrap();
    assert!(guns.turret(TURRET).is_none());
    assert_eq!(guns.stock(ship.id(), heavy_ap), 1);
    assert_eq!(check_tally(&guns, heavy_ap).chambered, 0);
}

#[test]
fn advance_to_is_hull_order_independent_and_monotonic() {
    let target_a = Ship::new(2, [60.0, 0.0, 0.0]).wall(0);
    let target_b = Ship::new(3, [40.0, 0.0, 0.0]).wall(0);
    let (ship, mut guns_ab) = armed([0.0; 3]);
    let mut guns_ba = guns_ab.clone();
    guns_ab.fire(TURRET, &ship).unwrap();
    guns_ba.fire(TURRET, &ship).unwrap();
    let sea = Sea { level: -50 };
    let ev_ab = guns_ab.advance_to(10_000, &sea, &[&target_a, &target_b, &ship]);
    let ev_ba = guns_ba.advance_to(10_000, &sea, &[&ship, &target_b, &target_a]);
    assert_eq!(ev_ab, ev_ba);
    let [Event::Hit { hull, .. }] = ev_ab[..] else {
        panic!("{ev_ab:?}");
    };
    assert_eq!(hull, HullId(3));

    let step_now = guns_ab.step();
    assert!(guns_ab
        .advance_to(5000, &sea, &[&target_b, &ship])
        .is_empty());
    assert_eq!(guns_ab.step(), step_now);
}

#[test]
fn remove_hull_keeps_in_flight_shell_and_conserves_tally() {
    let (ship, mut guns) = armed([0.0; 3]);
    let target = Ship::new(2, [80.0, 0.0, 0.0]).wall(0);
    let sea = Sea { level: -50 };
    guns.fire(TURRET, &ship).unwrap();
    guns.load(TURRET, Ammo::Ap).unwrap();
    let pre = check_tally(&guns, LIGHT_AP);
    assert_eq!((pre.flying, pre.chambered), (1, 1));

    guns.remove_hull(ship.id());
    let mid = check_tally(&guns, LIGHT_AP);
    assert_eq!(
        (mid.stocked, mid.chambered, mid.flying, mid.lost),
        (0, 0, 1, 4)
    );
    assert!(guns.turret(TURRET).is_none());

    let events = guns.advance_to(10_000, &sea, &[&target]);
    let [Event::Hit { hull, .. }] = events[..] else {
        panic!("{events:?}");
    };
    assert_eq!(hull, HullId(2));
    let end = check_tally(&guns, LIGHT_AP);
    assert_eq!((end.flying, end.spent, end.lost), (0, 1, 4));
}

#[test]
fn solid_terrain_ground_event_and_trace_impact_stay_in_hull() {
    let (ship, mut guns) = armed([0.0; 3]);
    let wall = SolidWall(50, -100);
    guns.fire(TURRET, &ship).unwrap();
    let events = guns.advance_to(10_000, &wall, &[&ship]);
    let [Event::Ground { cell, round, .. }] = events[..] else {
        panic!("{events:?}");
    };
    assert_eq!((cell[0], round), (50, LIGHT_AP));

    let (_, mut guns2) = armed([0.0; 3]);
    let target = Ship::new(2, [50.0, 0.0, 0.0]).wall(0);
    guns2.fire(TURRET, &ship).unwrap();
    let hit_events = guns2.advance_to(10_000, &Sea { level: -100 }, &[&target, &ship]);
    let [Event::Hit { cell, impact, .. }] = hit_events[..] else {
        panic!("{hit_events:?}");
    };
    let mut visited = Vec::new();
    trace_impact(cell, &impact, |c| {
        visited.push(c);
        visited.len() >= 4
    });
    assert_eq!((visited.len(), visited[0]), (4, cell));
    assert!(visited.iter().all(|c| c[0] >= cell[0]));
}

#[test]
fn shell_expires_after_max_life_and_world_point_stays_exact() {
    let (ship, mut guns) = armed([0.0; 3]);
    let sea = Sea {
        level: -1_000_000_000_000,
    };
    guns.aim(TURRET, 0, 45 * DEGREE).unwrap();
    guns.advance_to(5000, &sea, &[&ship]);
    let shell_id = guns.fire(TURRET, &ship).unwrap();
    let max_ms = 5000 + u64::from(MAX_LIFE_STEPS) * 1000 / u64::from(STEP_HZ);
    assert!(guns.advance_to(max_ms - 10, &sea, &[&ship]).is_empty());
    let done = guns.advance_to(max_ms, &sea, &[&ship]);
    assert_eq!(done, [Event::Expired { shell: shell_id }]);
    assert_eq!(check_tally(&guns, LIGHT_AP).spent, 1);

    let pt = WorldPoint::new(
        [1_000_000_000_000, 0, -1_000_000_000_000],
        [-1e-18, 0.0, 1.5],
    );
    assert!(pt.off.iter().all(|&o| (0.0..1.0).contains(&o)));
    assert_eq!(pt.cell[0], 1_000_000_000_000);
    assert_eq!(pt.off[0], 0.0);
    assert_eq!(pt.cell[2], -999_999_999_999);
    let rel = pt.from_origin([1_000_000_000_000.0, 0.0, -1_000_000_000_000.0]);
    assert!(rel[0].abs() < 1e-12 && (rel[2] - 1.5).abs() < 1e-12);
}

#[test]
fn all_facings_and_carrier_spin_transfer_velocity() {
    for facing in [Facing::PosX, Facing::PosZ, Facing::NegX, Facing::NegZ] {
        let mount = Mount::assemble(&directional_parts(Caliber::Light, facing, 2)).unwrap();
        assert_eq!(mount.facing(), facing);
        let dir = direction(facing.yaw(), 0);
        let f = mount.launch(Pose::REST, 0, 0);
        for (v, d) in f.velocity.iter().zip(dir) {
            assert!((v - d * mount.muzzle_speed()).abs() < 1e-9);
        }
    }

    let built_parts = parts(Caliber::Light, 3);
    let mount = Mount::assemble(&built_parts).unwrap();
    let ship = SpinShip {
        id: 1,
        pose: Pose {
            velocity: [4.0, 0.0, -2.0],
            spin: [0.0, 0.5, 0.0],
            ..Pose::REST
        },
        cells: built_parts.iter().map(|p| p.cell).collect(),
    };
    let mut guns = Gunnery::new();
    guns.add_turret(TURRET, ship.id(), mount).unwrap();
    guns.supply(ship.id(), LIGHT_AP, 1);
    guns.load(TURRET, Ammo::Ap).unwrap();
    guns.advance_to(4000, &Sea { level: -1000 }, &[&ship]);
    guns.fire(TURRET, &ship).unwrap();
    let flight = guns.shells().next().unwrap().2;
    assert_eq!(flight, mount.launch(ship.pose(guns.step()), 0, 0));
    assert!(flight.velocity[2] < -2.0);
}
