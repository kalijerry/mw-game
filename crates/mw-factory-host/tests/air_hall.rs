//! 飞机厂端到端：照一键图纸搭好、供料，出来的只有整架飞机。

mod hall_kit;
mod print_hall;

use hall_kit::Hall;
use mw_world::BlockPos;
use print_hall::{raise, stock};

const PLANE: &str = "vehicle_kit_plane";

/// 半成品和自己做的部件都留在厂里。
fn nothing_else_leaves(hall: &Hall, out: BlockPos) {
    for part in [
        "aero_skin",
        "fuselage_section",
        "fuselage_painted",
        "airframe_joined",
        "plane_untested",
        "vehicle_wing",
    ] {
        assert_eq!(hall.output(out, part), 0, "{part} 不该出厂");
    }
}

/// 图纸 61 格结构合 8 个机身段，铆两批、喷两批；机翼 123 片做十一批，尾舵 6 片一批，螺旋桨和陀螺仪各一个。
/// 料给足（含 6 台发动机与 123 片机翼），核心只给一个，正好出一架。
#[test]
fn the_hall_turns_aluminum_into_one_plane() {
    let (mut hall, ins, outs) = raise("air_hall");
    let goods = [
        ("plate_aluminum", 152),
        ("rod_aluminum", 66),
        ("paint_white", 6),
        ("gear_aluminum", 4),
        ("circuit", 2),
        ("copper_plate", 4),
        ("glass", 2),
        ("vehicle_core", 1),
        ("vehicle_engine", 12),
        ("vehicle_wheel", 6),
    ];
    stock(&mut hall, &ins, &goods);
    hall.run(400_000);
    assert_eq!(hall.output(outs[0], PLANE), 1);
    nothing_else_leaves(&hall, outs[0]);
}

/// 五档的路子不用铝：8 个机身段喷两批，固化一批用 8 个筒段，铺两批用 16 束碳纤维和 4 份树脂，碳化 8 块塑料板。
/// 其余部件给现成的（6 台发动机、123 片机翼），正好出一架。
#[test]
fn carbon_barrels_make_the_same_plane() {
    let (mut hall, ins, outs) = raise("air_hall");
    let goods = [
        ("plate_plastic", 16),
        ("resin", 8),
        ("paint_white", 3),
        ("glass", 1),
        ("vehicle_core", 1),
        ("vehicle_engine", 6),
        ("vehicle_wheel", 3),
        ("vehicle_wing", 123),
        ("vehicle_fin", 6),
        ("vehicle_propeller", 1),
        ("vehicle_gyro", 1),
    ];
    stock(&mut hall, &ins, &goods);
    hall.run(400_000);
    assert_eq!(hall.output(outs[0], PLANE), 1);
    nothing_else_leaves(&hall, outs[0]);
}

/// 车间没有陀螺仪的工位，用现成的；缺了它，合拢好的机体等着，补上才下线。
#[test]
fn the_shop_waits_for_a_missing_gyro() {
    let (mut hall, ins, outs) = raise("air_shop");
    let goods = [
        ("plate_aluminum", 144),
        ("rod_aluminum", 64),
        ("paint_white", 6),
        ("glass", 1),
        ("vehicle_core", 1),
        ("vehicle_engine", 6),
        ("vehicle_wheel", 3),
        ("vehicle_fin", 6),
        ("vehicle_propeller", 1),
    ];
    stock(&mut hall, &ins, &goods);
    hall.run(500_000);
    assert_eq!(hall.output(outs[0], PLANE), 0);
    stock(&mut hall, &ins, &[("vehicle_gyro", 1)]);
    hall.run(150_000);
    assert_eq!(hall.output(outs[0], PLANE), 1);
}
