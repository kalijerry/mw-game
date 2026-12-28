//! 拼装、装填、射界和弹药记账。

mod common;

use common::*;
use mw_gunnery::*;

#[test]
fn assembly_checks_every_part() {
    let good = parts(Caliber::Light, 3);
    let mount = Mount::assemble(&good).unwrap();
    assert_eq!((mount.barrel(), mount.facing()), (3, Facing::PosX));
    let err = |p: &[Part]| Mount::assemble(p).unwrap_err();
    assert_eq!(err(&good[1..]), AssembleError::Ring);
    assert_eq!(err(&parts(Caliber::Light, 1)), AssembleError::BarrelLength);
    assert_eq!(err(&parts(Caliber::Light, 6)), AssembleError::BarrelLength);
    assert_eq!(err(&parts(Caliber::Heavy, 0)), AssembleError::Barrel);
    let mut gap = parts(Caliber::Light, 4);
    gap.remove(4);
    assert_eq!(err(&gap), AssembleError::Stray);
    let mut mixed = good.clone();
    mixed[3].caliber = Caliber::Heavy;
    assert_eq!(err(&mixed), AssembleError::Caliber);
}

#[test]
fn longer_barrel_is_faster_but_turns_slower() {
    let short = Mount::assemble(&parts(Caliber::Heavy, 4)).unwrap();
    let long = Mount::assemble(&parts(Caliber::Heavy, 10)).unwrap();
    assert!(long.muzzle_speed() > short.muzzle_speed());
    assert!(long.traverse_rate() < short.traverse_rate());
    assert!(long.traverse_rate() > 0);
}

#[test]
fn reload_takes_game_time_and_arc_is_limited() {
    let ship = Ship::new(1, [0.0; 3]);
    let sea = Sea { level: -100 };
    let mut guns = Gunnery::new();
    let mount = Mount::assemble(&parts(Caliber::Light, 3)).unwrap();
    guns.add_turret(TURRET, ship.id(), mount).unwrap();
    assert_eq!(guns.load(TURRET, Ammo::Ap), Err(CommandError::NoAmmo));
    guns.supply(ship.id(), LIGHT_AP, 1);
    guns.load(TURRET, Ammo::Ap).unwrap();
    assert_eq!(guns.fire(TURRET, &ship), Err(FireError::NotLoaded));
    assert!(guns.advance_to(3990, &sea, &[&ship]).is_empty());
    let done = guns.advance_to(4000, &sea, &[&ship]);
    assert_eq!(done, [Event::Loaded { turret: TURRET }]);

    assert_eq!(
        guns.aim(TURRET, 151 * DEGREE, 0),
        Err(CommandError::OutOfArc)
    );
    assert_eq!(
        guns.aim(TURRET, 0, 46 * DEGREE),
        Err(CommandError::OutOfArc)
    );
    guns.aim(TURRET, -90 * DEGREE, 10 * DEGREE).unwrap();
    guns.advance_to(5000, &sea, &[&ship]);
    let turret = guns.turret(TURRET).unwrap();
    assert_eq!(turret.yaw, -mount.traverse_rate() * 120);
    assert_eq!(turret.pitch, 10 * DEGREE);
}

#[test]
fn every_round_is_in_exactly_one_place() {
    let check = |g: &Gunnery| {
        let t = g.tally(LIGHT_AP);
        assert_eq!(
            t.supplied,
            t.stocked + t.chambered + t.flying + t.spent + t.lost,
            "{t:?}"
        );
        t
    };
    let (ship, mut guns) = armed([0.0; 3]);
    let sea = Sea { level: -5 };
    check(&guns);
    guns.unload(TURRET).unwrap();
    assert_eq!(check(&guns).stocked, 5);
    guns.load(TURRET, Ammo::Ap).unwrap();
    assert_eq!(guns.load(TURRET, Ammo::Ap), Err(CommandError::NotEmpty));
    guns.advance_to(8000, &sea, &[&ship]);
    guns.fire(TURRET, &ship).unwrap();
    assert_eq!(check(&guns).flying, 1);
    guns.load(TURRET, Ammo::Ap).unwrap();
    guns.advance_to(12_000, &sea, &[&ship]);
    assert_eq!(check(&guns).spent, 1);
    guns.remove_hull(ship.id());
    let end = check(&guns);
    assert_eq!((end.lost, end.stocked, end.chambered), (4, 0, 0));
}

#[test]
fn own_superstructure_blocks_the_gun() {
    let (mut ship, mut guns) = armed([0.0; 3]);
    ship.cells.insert([20, 2, 0]);
    assert_eq!(guns.fire(TURRET, &ship), Err(FireError::Blocked));
    assert_eq!(guns.tally(LIGHT_AP).chambered, 1);
    ship.cells.remove(&[20, 2, 0]);
    guns.fire(TURRET, &ship).unwrap();
}

#[test]
fn trig_matches_the_standard_library() {
    for mdeg in (-720_000..=720_000).step_by(777) {
        let (s, c) = sin_cos(mdeg);
        let rad = f64::from(mdeg) / 1000.0 * std::f64::consts::PI / 180.0;
        assert!((s - rad.sin()).abs() < 1e-9 && (c - rad.cos()).abs() < 1e-9);
    }
}
