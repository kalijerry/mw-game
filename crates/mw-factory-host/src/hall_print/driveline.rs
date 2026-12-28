//! 传动总装厂：热加工在西北角，箱体和总装两个长件工位在南排连成一线；
//! 齿轮和跑合这两个怕振的工位放在东头，离模锻压力线十格以上。十二个进料口（一口一样料）、出料口和流体口在南墙，接电在东墙。

use super::{HallPrint, PrintCell};

/// 图纸。柜子和设备登记的都是主格。
pub(super) const DRIVELINE_HALL: HallPrint = HallPrint {
    id: "driveline_hall",
    terminal_block: "plant_terminal_driveline",
    terminal: [1, 1, 6],
    last: [43, 7, 14],
    shell,
    rooms: None,
    fixtures: &[
        ([4, 1, 2], "plant_control"),
        ([6, 1, 2], "plant_power"),
        ([9, 1, 2], "plant_furnace"),
        ([13, 1, 2], "dl_billet_furnace_t4"),
        ([18, 1, 2], "dl_forge_press_t4"),
        ([23, 1, 2], "dl_temper_line_t4"),
        ([4, 1, 8], "plant_control"),
        ([6, 1, 8], "plant_power"),
        ([10, 1, 8], "dl_box_cell_t4"),
        ([15, 1, 8], "dl_drive_line_t4"),
        ([29, 1, 8], "dl_gear_center_t4"),
        ([33, 1, 8], "dl_run_in_t4"),
        ([37, 1, 8], "plant_control"),
        ([39, 1, 8], "plant_power"),
        ([3, 1, 14], "port_item_in"),
        ([5, 1, 14], "port_item_in"),
        ([7, 1, 14], "port_item_in"),
        ([9, 1, 14], "port_item_in"),
        ([11, 1, 14], "port_item_in"),
        ([13, 1, 14], "port_item_in"),
        ([15, 1, 14], "port_item_in"),
        ([17, 1, 14], "port_item_in"),
        ([19, 1, 14], "port_item_in"),
        ([21, 1, 14], "port_item_in"),
        ([23, 1, 14], "port_item_in"),
        ([25, 1, 14], "port_item_in"),
        ([27, 1, 14], "port_item_out"),
        ([29, 1, 14], "port_item_out"),
        ([31, 1, 14], "port_fluid_in_t4"),
        ([33, 1, 14], "port_fluid_in_t4"),
        ([35, 1, 14], "port_fluid_out_t4"),
        ([37, 1, 14], "port_fluid_out_t4"),
        ([40, 1, 14], "cleanroom_door"),
        ([40, 2, 14], "cleanroom_door"),
        ([43, 1, 2], "port_energy_t4"),
        ([43, 1, 4], "port_energy_t4"),
        ([43, 1, 8], "port_energy_t4"),
        ([43, 1, 10], "port_energy_t4"),
    ],
};

fn shell([_, y, _]: PrintCell) -> &'static str {
    match y {
        0 | 7 => "plant_roof",
        _ => "plant_wall",
    }
}
