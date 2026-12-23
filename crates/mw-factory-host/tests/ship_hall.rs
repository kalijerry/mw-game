//! 造船厂端到端：照一键图纸搭好、供料，出来的只有整船。

mod hall_kit;
mod print_hall;

use print_hall::{raise, stock};

/// 一条船要 27 个分段：焊接一批 4 段、涂装一批 4 段，得做 28 段，用 56 块船体板（56 钢板）和 7 份涂料。
/// 舵一批两片用 4 钢板，螺旋桨 6 铜板；发动机 6 台和核心 1 个是现成的。按这个数给料，正好出一条。
#[test]
fn the_hall_turns_plate_into_one_boat() {
    let (mut hall, ins, outs) = raise("ship_hall");
    let goods = [
        ("plate_steel", 60),
        ("paint_white", 7),
        ("copper_plate", 6),
        ("vehicle_engine", 6),
        ("vehicle_core", 1),
    ];
    stock(&mut hall, &ins, &goods);
    hall.run(300_000);
    assert_eq!(hall.output(outs[0], "vehicle_kit_boat"), 1);
    for part in ["hull_plate", "hull_block", "hull_painted", "hull_joined"] {
        assert_eq!(hall.output(outs[0], part), 0, "{part} 不该出厂");
    }
}

/// 船台车间没有螺旋桨和舵的工位，用现成的；缺舵时合拢好的船体等着，补上才下线。
#[test]
fn the_slipway_shop_waits_for_a_missing_rudder() {
    let (mut hall, ins, outs) = raise("ship_shop");
    let goods = [
        ("plate_steel", 56),
        ("paint_white", 7),
        ("vehicle_propeller", 1),
        ("vehicle_engine", 6),
        ("vehicle_core", 1),
    ];
    stock(&mut hall, &ins, &goods);
    hall.run(500_000);
    assert_eq!(hall.output(outs[0], "vehicle_kit_boat"), 0);
    stock(&mut hall, &ins, &[("vehicle_fin", 2)]);
    hall.run(120_000);
    assert_eq!(hall.output(outs[0], "vehicle_kit_boat"), 1);
}
