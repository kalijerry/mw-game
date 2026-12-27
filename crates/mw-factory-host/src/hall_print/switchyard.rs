//! 开关与铁塔车间：铁塔角钢在北排，开关柜在南排。进出料和流体在南墙，接电在东墙。

use super::{HallPrint, PrintCell};

/// 图纸。柜子登记的是主格。
pub(super) const SWITCHYARD_HALL: HallPrint = HallPrint {
    id: "switchyard_hall",
    terminal_block: "plant_terminal_switchyard",
    terminal: [1, 1, 6],
    last: [35, 6, 14],
    shell,
    rooms: None,
    fixtures: &[
        ([5, 1, 2], "angle_mill_t4"),
        ([8, 1, 2], "angle_punch_t4"),
        ([11, 1, 2], "plant_control"),
        ([13, 1, 2], "plant_power"),
        ([17, 1, 2], "angle_pickler_t4"),
        ([21, 1, 2], "galvanize_bath_t4"),
        ([4, 1, 8], "breaker_bench_t4"),
        ([7, 1, 8], "instr_winder_t4"),
        ([10, 1, 8], "plant_control"),
        ([12, 1, 8], "plant_power"),
        ([15, 1, 8], "relay_bench_t4"),
        ([19, 1, 8], "cabinet_bench_t4"),
        ([22, 1, 8], "plant_control"),
        ([24, 1, 8], "plant_power"),
        ([28, 1, 8], "cabinet_test_t4"),
        ([3, 1, 14], "port_item_in"),
        ([5, 1, 14], "port_item_in"),
        ([7, 1, 14], "port_item_in"),
        ([9, 1, 14], "port_item_out"),
        ([17, 1, 14], "port_item_in"),
        ([19, 1, 14], "port_item_in"),
        ([21, 1, 14], "port_item_in"),
        ([23, 1, 14], "port_fluid_in_t4"),
        ([25, 1, 14], "port_fluid_out_t4"),
        ([12, 1, 14], "cleanroom_door"),
        ([12, 2, 14], "cleanroom_door"),
        ([35, 1, 2], "port_energy_t4"),
        ([35, 1, 4], "port_energy_t4"),
        ([35, 1, 8], "port_energy_t4"),
        ([35, 1, 10], "port_energy_t4"),
    ],
};

fn shell([_, y, _]: PrintCell) -> &'static str {
    match y {
        0 | 6 => "plant_roof",
        _ => "plant_wall",
    }
}
