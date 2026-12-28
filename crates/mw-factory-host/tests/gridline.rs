//! 架空线路：两端间隔摆对、塔连上，过了放线时间对面就有电；两回里断一回，另一回照送。

mod hall_kit;

use hall_kit::Hall;
use mw_world::{BlockPos, AIR};

const fn p(x: i64, y: i64, z: i64) -> BlockPos {
    BlockPos::new(x, y, z)
}

/// 一回线：间隔在 x=5 和 x=33，中间三基塔。电缆接在间隔顶上。
fn circuit(hall: &mut Hall, z: i64) {
    for (x, block) in [
        (3, "bay_transformer_t4"),
        (4, "bay_switch_t4"),
        (5, "line_bay_t4"),
        (7, "line_tower_terminal_t4"),
        (19, "line_tower_straight_t4"),
        (31, "line_tower_terminal_t4"),
        (33, "line_bay_t4"),
        (34, "bay_switch_t4"),
        (35, "bay_transformer_t4"),
    ] {
        hall.put(p(x, 2, z), block);
    }
    hall.put(p(5, 3, z), "cable_t4");
    hall.put(p(33, 3, z), "cable_t4");
}

#[test]
fn a_line_carries_power_and_the_second_circuit_covers_a_break() {
    let mut hall = Hall::open(None);
    circuit(&mut hall, 10);
    circuit(&mut hall, 14);
    hall.put(p(5, 4, 10), "creative_source");
    hall.put(p(5, 4, 14), "creative_source");
    hall.run(100);
    let card = hall.state.grid_card(hall.at(p(5, 2, 10))).unwrap();
    assert_eq!(
        (card.code, card.towers, card.length),
        (0, 3, 28),
        "{card:?}"
    );
    assert!(card.progress < 1000);
    hall.run(20_000);
    let card = hall.state.grid_card(hall.at(p(33, 2, 10))).unwrap();
    assert_eq!((card.progress, card.ring), (1000, true), "{card:?}");

    hall.world.set_block(hall.at(p(19, 2, 10)), AIR);
    hall.run(100);
    let broken = hall.state.grid_card(hall.at(p(5, 2, 10))).unwrap();
    assert_eq!((broken.code, broken.at), (5, [7, 2, 10]), "{broken:?}");
    let other = hall.state.grid_card(hall.at(p(5, 2, 14))).unwrap();
    assert_eq!((other.progress, other.ring), (1000, false), "{other:?}");
}
