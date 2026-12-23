//! 机器人厂端到端：照一键图纸搭好、供料，出来的只有调试过的机器人。

mod hall_kit;
mod print_hall;

use hall_kit::Hall;
use mw_world::{BlockAccess, BlockPos, BlockRegistry};
use print_hall::{raise, stock};

const CARRIER: &str = "robot_carrier";
const BUILDER: &str = "robot_builder";

/// 半成品都留在厂里。
fn nothing_else_leaves(hall: &Hall, out: BlockPos) {
    for part in [
        "servo_motor",
        "joint_reducer",
        "flat_coil",
        "joint_module",
        "sensor_head",
        "carrier_untested",
        "builder_untested",
    ] {
        assert_eq!(hall.output(out, part), 0, "{part} 不该出厂");
    }
}

/// 只给铝不给施工机的钢：一架搬运机要 6 个关节，做两批 8 个，用 8 台电机和 8 只减速器；
/// 铜线 32、钢板 4、齿轮 16、钢棒 4、铝板 4 + 6、控制板 2。感知头一批两个，用一片芯片、2 玻璃、1 塑料板。
#[test]
fn the_hall_builds_a_carrier_from_wire_and_gears() {
    let (mut hall, ins, outs) = raise("robot_hall");
    let goods = [
        ("wire", 32),
        ("plate_steel", 4),
        ("gear_steel", 16),
        ("rod_steel", 4),
        ("plate_aluminum", 10),
        ("control_board_t5", 2),
        ("ic_g3", 1),
        ("glass", 2),
        ("plate_plastic", 1),
        ("battery_pack_t2", 1),
    ];
    stock(&mut hall, &ins, &goods);
    hall.run(300_000);
    assert_eq!(hall.output(outs[0], CARRIER), 1);
    nothing_else_leaves(&hall, outs[0]);
}

/// 七档的路子不用铜线、齿轮和控制板：一架施工机 16 个关节，两批直驱关节用 16 只线圈、4 块铝板、2 片芯片；
/// 线圈两批用 8 张铜箔、2 份树脂。
#[test]
fn printed_coils_make_a_builder_without_gears() {
    let (mut hall, ins, outs) = raise("robot_hall");
    let goods = [
        ("copper_foil", 8),
        ("resin", 2),
        ("plate_aluminum", 4),
        ("ic_g3", 3),
        ("glass", 2),
        ("plate_plastic", 1),
        ("battery_pack_t2", 2),
        ("plate_steel", 8),
    ];
    stock(&mut hall, &ins, &goods);
    hall.run(300_000);
    assert_eq!(hall.output(outs[0], BUILDER), 1);
    nothing_else_leaves(&hall, outs[0]);
}

/// 车间没有封装厂的芯片也能出搬运机：感知头用六档控制板手装。
#[test]
fn the_shop_needs_no_packaged_chips() {
    let (mut hall, ins, outs) = raise("robot_shop");
    let goods = [
        ("wire", 32),
        ("plate_steel", 4),
        ("gear_steel", 16),
        ("rod_steel", 4),
        ("plate_aluminum", 10),
        ("control_board_t5", 2),
        ("control_board_t6", 1),
        ("glass", 2),
        ("plate_plastic", 1),
        ("battery_pack_t2", 1),
    ];
    stock(&mut hall, &ins, &goods);
    hall.run(300_000);
    assert_eq!(hall.output(outs[0], CARRIER), 1);
    nothing_else_leaves(&hall, outs[0]);
}

/// 撬掉防静电地板，厂房就停；铺回去接着做，料一件不丢。
#[test]
fn bare_floor_stops_the_line() {
    let (mut hall, ins, outs) = raise("robot_shop");
    let near = ins[0];
    let floor = hall.reg.lookup("base:plant_esd_floor").unwrap();
    let tiles: Vec<_> = (0..40)
        .flat_map(|x| (-4..40).map(move |z| near.offset([x, -1, z])))
        .filter(|p| hall.world.block(*p) == Some(floor))
        .collect();
    assert!(tiles.len() > 70, "{}", tiles.len());
    for at in &tiles {
        hall.put(*at, "concrete");
    }
    hall.run(20_000);
    let goods = [("wire", 16), ("plate_steel", 2), ("carrier_untested", 1)];
    stock(&mut hall, &ins, &goods);
    hall.run(60_000);
    assert_eq!(hall.output(outs[0], CARRIER), 0);
    for at in &tiles {
        hall.put(*at, "plant_esd_floor");
    }
    hall.run(60_000);
    assert_eq!(hall.output(outs[0], CARRIER), 1);
}
