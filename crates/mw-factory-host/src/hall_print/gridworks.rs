//! 电网器材厂：瓷件各工位挨着排在北排，每几台共用一组柜子。进出料在南墙，接电在东墙。

use super::{HallPrint, PrintCell};

/// 图纸。柜子登记的是主格：控制柜宽 2、配电柜宽 3，主格都在左起第二格。
pub(super) const GRIDWORKS_HALL: HallPrint = HallPrint {
    id: "gridworks_hall",
    terminal_block: "plant_terminal_gridworks",
    terminal: [1, 1, 6],
    last: [47, 6, 8],
    shell,
    rooms: None,
    fixtures: &[
        ([5, 1, 2], "porcelain_mill_t4"),
        ([9, 1, 2], "porcelain_crusher_t4"),
        ([12, 1, 2], "plant_control"),
        ([14, 1, 2], "plant_power"),
        ([17, 1, 2], "porcelain_press_t4"),
        ([21, 1, 2], "porcelain_dryer_t4"),
        ([24, 1, 2], "plant_control"),
        ([26, 1, 2], "plant_power"),
        ([29, 1, 2], "porcelain_glazer_t4"),
        ([33, 1, 2], "porcelain_kiln_t4"),
        ([37, 1, 2], "plant_control"),
        ([39, 1, 2], "plant_power"),
        ([43, 1, 2], "hipot_bench_t4"),
        ([3, 1, 8], "port_item_in"),
        ([5, 1, 8], "port_item_in"),
        ([7, 1, 8], "port_item_in"),
        ([9, 1, 8], "port_item_out"),
        ([12, 1, 8], "cleanroom_door"),
        ([12, 2, 8], "cleanroom_door"),
        ([47, 1, 2], "port_energy_t4"),
        ([47, 1, 4], "port_energy_t4"),
    ],
};

fn shell([_, y, _]: PrintCell) -> &'static str {
    match y {
        0 | 6 => "plant_roof",
        _ => "plant_wall",
    }
}
