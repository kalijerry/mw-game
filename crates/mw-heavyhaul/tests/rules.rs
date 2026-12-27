//! 整装和拆运两种做法的取舍，以及路线、吊装卡在哪里。

use mw_heavyhaul::*;

const TOWER: Piece = Piece {
    length: 18,
    width: 4,
    height: 4,
    tonnes: 120,
};

const FLATBED: Carrier = Carrier {
    mode: Mode::Road,
    deck_length: 24,
    deck_height: 1,
    capacity: 160,
    tare: 40,
    turn_radius: 12,
    blocks_per_min: 90,
};

const fn leg(mode: Mode, length: u32) -> Leg {
    Leg {
        mode,
        length,
        width: None,
        clearance: None,
        bend: None,
        bridge: None,
    }
}

#[test]
fn a_route_names_the_first_leg_that_is_too_tight() {
    let mut legs = [leg(Mode::Road, 100); 3];
    legs[1].bridge = Some(150);
    legs[2].clearance = Some(4);
    let stopped = check(TOWER, FLATBED, &legs).unwrap_err();
    assert_eq!((stopped.leg, stopped.limit), (Some(1), Limit::Bridge));
    assert_eq!((stopped.need, stopped.have), (160, 150));
    legs[1].bridge = Some(160);
    let stopped = check(TOWER, FLATBED, &legs).unwrap_err();
    assert_eq!((stopped.leg, stopped.limit), (Some(2), Limit::Clearance));
    legs[2].clearance = Some(5);
    assert_eq!(check(TOWER, FLATBED, &legs), Ok(()));
    assert_eq!(travel_secs(FLATBED, &legs), Some(200));
}

#[test]
fn splitting_gets_round_a_bend_but_costs_site_work() {
    let mut legs = [leg(Mode::Road, 90)];
    legs[0].bend = Some(20);
    let whole = split(TOWER, 1).unwrap();
    let stopped = check(whole.part, FLATBED, &legs).unwrap_err();
    assert_eq!((stopped.limit, stopped.need), (Limit::Bend, 36));
    let halves = split(TOWER, 2).unwrap();
    assert_eq!(check(halves.part, FLATBED, &legs), Ok(()));
    assert!(halves.stations > whole.stations && halves.secs > whole.secs);
    assert_eq!(split(TOWER, 9), None);
}

#[test]
fn water_takes_what_the_road_cannot() {
    let barge = Carrier {
        mode: Mode::Water,
        deck_length: 40,
        capacity: 800,
        turn_radius: 0,
        blocks_per_min: 60,
        ..FLATBED
    };
    let mut legs = [leg(Mode::Water, 300)];
    legs[0].bend = Some(5);
    assert_eq!(check(TOWER, barge, &legs), Ok(()));
    let stopped = check(TOWER, barge, &[leg(Mode::Road, 10)]).unwrap_err();
    assert_eq!(stopped.limit, Limit::WrongMode);
}

#[test]
fn a_near_small_crane_or_two_cranes_do_the_lift() {
    let small = Crane {
        max_tonnes: 100,
        moment: 800,
        footing: 3,
        reach: 16,
    };
    let big = Crane {
        max_tonnes: 250,
        moment: 3_000,
        footing: 6,
        reach: 32,
    };
    let over = lift(TOWER.tonnes, &[(small, 8)]).unwrap_err();
    assert_eq!(
        over,
        LiftRefusal::Overload {
            need: 120,
            have: 100
        }
    );
    // 两台抬吊，各按八成用。
    let pair = lift(TOWER.tonnes, &[(small, 8), (small, 8)]).unwrap();
    assert_eq!(pair.capacity, 160);
    assert_eq!(lift(TOWER.tonnes, &[(big, 20)]).unwrap().spare, 30);
    // 大吊机支腿大，贴着就位点站不下。
    assert_eq!(
        lift(TOWER.tonnes, &[(big, 5)]),
        Err(LiftRefusal::OutOfReach(0))
    );
}
