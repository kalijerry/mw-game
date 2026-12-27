//! 同位素车间：水池、热室和分装台要朝一个方向走，工位在北排挨着排成一条直线，共用柜子。进出料在南墙，接电在东墙。

use super::{HallPrint, PrintCell};

/// 图纸。柜子登记的是主格：控制柜宽 2、配电柜宽 3，主格都在左起第二格。
pub(super) const ISOTOPE_HALL: HallPrint = HallPrint {
    id: "isotope_hall",
    terminal_block: "plant_terminal_isotope",
    terminal: [1, 1, 6],
    last: [29, 5, 8],
    shell,
    rooms: None,
    fixtures: &[
        ([2, 1, 2], "iso_target_press"),
        ([4, 1, 2], "plant_control"),
        ([6, 1, 2], "plant_power"),
        ([8, 1, 2], "iso_core_channel"),
        ([9, 1, 2], "iso_beam_target"),
        ([11, 1, 2], "plant_power"),
        ([14, 1, 2], "plant_control"),
        ([15, 1, 2], "iso_pool"),
        ([16, 1, 2], "iso_hot_cell"),
        ([17, 1, 2], "iso_manipulator"),
        ([19, 1, 2], "plant_control"),
        ([20, 1, 2], "iso_hot_cell_heavy"),
        ([21, 1, 2], "iso_manipulator"),
        ([23, 1, 2], "plant_power"),
        ([25, 1, 2], "iso_dispenser"),
        ([27, 1, 2], "plant_control"),
        ([3, 1, 8], "port_item_in"),
        ([5, 1, 8], "port_item_in"),
        ([7, 1, 8], "port_item_in"),
        ([9, 1, 8], "port_item_out"),
        ([12, 1, 8], "cleanroom_door"),
        ([12, 2, 8], "cleanroom_door"),
        ([29, 1, 2], "port_energy_t6"),
        ([29, 1, 4], "port_energy_t6"),
    ],
};

fn shell([_, y, _]: PrintCell) -> &'static str {
    match y {
        0 | 5 => "plant_roof",
        _ => "plant_wall",
    }
}
