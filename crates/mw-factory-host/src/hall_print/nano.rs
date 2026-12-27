//! 纳米碳车间：一排沉积炉、酸槽和分散纺丝机，屋顶一排排风扇。进出料和流体都在南墙，接电在东墙。

use super::{HallPrint, PrintCell};

/// 图纸。
pub(super) const NANO_SHOP: HallPrint = HallPrint {
    id: "nano_shop",
    terminal_block: "plant_terminal_nano",
    terminal: [1, 1, 6],
    last: [58, 8, 9],
    shell: shell,
    rooms: None,
    fixtures: &[
        ([3, 1, 2], "plant_control"),
        ([6, 1, 2], "nano_cvd_short_t6"),
        ([11, 1, 2], "nano_cvd_long_t6"),
        ([16, 1, 2], "plant_furnace"),
        ([21, 1, 2], "nano_cvd_graphene_t6"),
        ([25, 1, 2], "plant_power"),
        ([29, 1, 2], "nano_wash_short_t6"),
        ([33, 1, 2], "nano_wash_long_t6"),
        ([36, 1, 2], "plant_pump"),
        ([40, 1, 2], "nano_etch_t6"),
        ([43, 1, 2], "plant_control"),
        ([45, 1, 2], "nano_disperser_t6"),
        ([50, 1, 2], "nano_spinner_t6"),
        ([54, 1, 2], "plant_power"),
        ([3, 1, 9], "port_item_in"),
        ([5, 1, 9], "port_item_in"),
        ([7, 1, 9], "port_item_in"),
        ([9, 1, 9], "port_item_in"),
        ([11, 1, 9], "port_fluid_in_t4"),
        ([13, 1, 9], "port_fluid_in_t4"),
        ([15, 1, 9], "port_fluid_in_t4"),
        ([17, 1, 9], "port_fluid_out_t4"),
        ([19, 1, 9], "port_fluid_out_t4"),
        ([21, 1, 9], "port_item_out"),
        ([24, 1, 9], "cleanroom_door"),
        ([24, 2, 9], "cleanroom_door"),
        ([58, 1, 3], "port_energy_t6"),
        ([58, 1, 5], "port_energy_t6"),
        ([58, 1, 7], "port_energy_t6"),
        ([58, 1, 9], "port_energy_t6"),
    ],
};

/// 中间一排排风扇，其余封顶。
fn shell([x, y, z]: PrintCell) -> &'static str {
    match y {
        0 => "cleanroom_panel",
        8 if z == 6 && x % 2 == 1 => "plant_exhaust",
        8 => "plant_roof",
        _ => "plant_wall",
    }
}
