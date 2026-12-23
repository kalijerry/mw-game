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

/// 图纸 75 格结构合 10 个机身段，铆三批、喷三批；机翼 117 片做十批，尾舵 6 片一批，螺旋桨和陀螺仪各一个。
/// 蒙皮用 24 + 40 + 2 = 66 张，拉九批；铝板 72 + 4，铝杆 12 + 20 + 1。料多给一倍，核心只给一个，正好出一架。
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
        ("vehicle_engine", 8),
        ("vehicle_wheel", 6),
    ];
    stock(&mut hall, &ins, &goods);
    hall.run(400_000);
    assert_eq!(hall.output(outs[0], PLANE), 1);
    nothing_else_leaves(&hall, outs[0]);
}

/// 五档的路子不用铝：10 个机身段要喷 12 段，固化两批用 16 个筒段，铺四批用 32 束碳纤维和 8 份树脂，碳化 16 块塑料板。
/// 其余部件给现成的，正好出一架。
#[test]
fn carbon_barrels_make_the_same_plane() {
    let (mut hall, ins, outs) = raise("air_hall");
    let goods = [
        ("plate_plastic", 16),
        ("resin", 8),
        ("paint_white", 3),
        ("glass", 1),
        ("vehicle_core", 1),
        ("vehicle_engine", 4),
        ("vehicle_wheel", 3),
        ("vehicle_wing", 117),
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
        ("vehicle_engine", 4),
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
