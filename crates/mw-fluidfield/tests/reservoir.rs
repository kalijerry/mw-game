use mw_fluidfield::reservoir::{
    produce, recovery_percent, Bit, Drilled, Method, Reservoir, FRACTURE_BOOST_CYCLES,
};
use mw_fluidfield::{Field, FieldId};

fn field(x: i64, z: i64) -> Field {
    Field {
        id: FieldId { x, z },
        fluid: "crude_oil".into(),
        reserve: 10_000,
        rate: 100,
    }
}

const DEEP: Reservoir = Reservoir {
    depth: 2500,
    pressure: 120,
};

#[test]
fn conditions_are_stable_and_in_range_even_far_out() {
    for x in [-1_000_000_000_000_i64, -3, 0, 7, 1_000_000_000_000] {
        let r = Reservoir::of(&field(x, -x));
        assert_eq!(r, Reservoir::of(&field(x, -x)));
        assert!((600..3000).contains(&r.depth));
        assert!((90..140).contains(&r.pressure));
    }
}

#[test]
fn drilling_needs_heavy_enough_mud_and_the_right_bit() {
    let (low, high) = DEEP.mud_window();
    assert_eq!(DEEP.drill(low - 1, Bit::Hard), Drilled::Kick);
    let Drilled::Done {
        metres_ms,
        lost_mud,
    } = DEEP.drill(high, Bit::Hard)
    else {
        panic!("窗口内应打成");
    };
    assert_eq!(lost_mud, 0);
    assert_eq!(
        DEEP.drill(high + 4, Bit::Soft),
        Drilled::Done {
            metres_ms: metres_ms * 2,
            lost_mud: 4
        }
    );
    assert_eq!(DEEP.casing_strings(), 3);
}

#[test]
fn a_depleted_well_stops_flowing_until_something_lifts_it() {
    let low = DEEP.pressure_at(5_000, 10_000);
    assert!(!DEEP.flows_naturally(low));
    assert_eq!(produce(&DEEP, low, 100, Method::Natural, 0).oil, 0);
    assert!(produce(&DEEP, low, 100, Method::GasLift, 0).oil > 0);
}

#[test]
fn each_method_has_its_own_cost() {
    let oil = |m, age| produce(&DEEP, DEEP.pressure, 1000, m, age).oil;
    // 注水起初多出油，含水高了以后反而不如气举。
    assert!(oil(Method::Water, 0) > oil(Method::GasLift, 0));
    assert!(oil(Method::Water, 1600) < oil(Method::GasLift, 1600));
    // 压裂先多后少。
    assert!(oil(Method::Fracture, 0) > oil(Method::Water, 0));
    assert!(oil(Method::Fracture, FRACTURE_BOOST_CYCLES) < oil(Method::Natural, 0));
}

#[test]
fn a_stream_never_loses_or_creates_liquid() {
    let s = produce(&DEEP, DEEP.pressure, 1000, Method::Water, 40);
    assert_eq!(s.oil + s.gas + s.water, 1300);
}

#[test]
fn crowding_wells_lowers_total_recovery() {
    assert_eq!(recovery_percent(1), 100);
    assert!(recovery_percent(3) < recovery_percent(2));
    assert_eq!(recovery_percent(100), 60);
}
