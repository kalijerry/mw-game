//! 纺织车间的摆法：天轴上的机器要排成一条直线，漂白机要离梳棉机远。摆错了出不了帆布。

mod hall_kit;
/// 这里只借纺织这一座的搭法和料单。
#[allow(dead_code)]
mod plant_kit;
mod print_hall;

use mw_world::{BlockPos, AIR};
use plant_kit::cases::TEXTILE;
use plant_kit::works::Works;
use print_hall::TERMINAL;

/// 图纸终端在 (2,1,1)，图上一格在世界里的位置。
fn at([x, y, z]: [i32; 3]) -> BlockPos {
    TERMINAL.offset([x - 2, y - 1, z - 1])
}

/// 照图纸搭好，把几块设备挪个地方，再照手算的料跑一轮；返回织出的帆布。
fn canvas_after(moves: &[([i32; 3], [i32; 3], &str)]) -> u32 {
    let mut works = Works::open(&TEXTILE);
    for &(from, _, _) in moves {
        works.hall.world.set_block(at(from), AIR);
    }
    works.hall.sweep();
    for &(_, to, name) in moves {
        works.hall.put(at(to), name);
    }
    works.hall.flush();
    works.feed();
    works.run(TEXTILE.ms);
    works.made()
}

#[test]
fn a_frame_off_the_shaft_stops_spinning() {
    // 还挨着两边的机器和柜子，只是主格往南错了一格。
    let moved = [([7, 1, 3], [7, 1, 4], "textile_frame_t3")];
    assert_eq!(canvas_after(&moved), 0);
}

#[test]
fn the_vat_has_to_stand_well_clear_of_the_card() {
    let beside = |x| {
        [
            ([29, 1, 9], [x, 1, 12], "textile_bleach_vat_t3"),
            ([28, 1, 12], [x - 1, 1, 15], "plant_control"),
            ([29, 1, 12], [x, 1, 15], "plant_power"),
        ]
    };
    // 梳棉机主格在 (3,3)：两个方向都只隔九格，飞花够得着火；隔到十格就照常开工。
    assert_eq!(canvas_after(&beside(12)), 0);
    assert_eq!(canvas_after(&beside(13)), TEXTILE.made.1);
}
