//! 联络开关：两边都有机组时对不上相位合不上，看读数等到同相再合。

mod hall_kit;

use hall_kit::Hall;
use mw_machine::Tie;
use mw_world::BlockPos;

const SWITCH: BlockPos = BlockPos::new(4, 8, 8);

/// 开关两边各一段线、一台发电机；先合上开关接线，再拉开。
fn two_sides(fuel_right: bool) -> Hall {
    let mut hall = Hall::open(None);
    hall.put(SWITCH, "grid_switch");
    let sides = [(3, 2), (5, 6)];
    for (cable, generator) in sides {
        hall.put(BlockPos::new(cable, 8, 8), "cable_t4");
        hall.put(BlockPos::new(generator, 8, 8), "generator_t2");
    }
    hall.run(100);
    for (i, (_, x)) in sides.into_iter().enumerate() {
        if i == 1 && !fuel_right {
            continue;
        }
        let at = hall.at(BlockPos::new(x, 8, 8));
        assert!(hall.state.industry.add_fuel(at, "coal", 8) > 0);
    }
    let at = hall.at(SWITCH);
    assert!(hall.state.industry.use_block(at));
    hall.run(100);
    hall
}

fn tie(hall: &Hall) -> Tie {
    hall.state.switch_card(hall.at(SWITCH)).unwrap().tie
}

#[test]
fn a_dead_side_closes_at_once() {
    assert_eq!(tie(&two_sides(false)), Tie::Free);
}

#[test]
fn two_live_sides_wait_for_phase() {
    let mut hall = two_sides(true);
    let mut waited = 0;
    while !matches!(tie(&hall), Tie::Ready { .. }) {
        assert!(matches!(tie(&hall), Tie::Wait { .. }), "{:?}", tie(&hall));
        hall.run(1_000);
        waited += 1;
        assert!(waited < 100, "一圈之内该同相");
    }
}
