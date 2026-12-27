//! 电网器材厂：瓷件各工位在北排，变压器各工位在南排，每几台共用一组柜子。进出料和流体在南墙，接电在东墙。

use super::{HallPrint, PrintCell};

/// 图纸。柜子登记的是主格：控制柜宽 2、配电柜宽 3，主格都在左起第二格。
pub(super) const GRIDWORKS_HALL: HallPrint = HallPrint {
    id: "gridworks_hall",
    terminal_block: "plant_terminal_gridworks",
    terminal: [1, 1, 6],
    last: [47, 6, 14],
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
        ([5, 1, 8], "xfmr_oil_purifier_t4"),
        ([8, 1, 8], "xfmr_oil_filter_t4"),
        ([11, 1, 8], "plant_control"),
        ([13, 1, 8], "plant_power"),
        ([17, 1, 8], "xfmr_tank_welder_t4"),
        ([20, 1, 8], "xfmr_stacker_t4"),
        ([23, 1, 8], "plant_control"),
        ([25, 1, 8], "plant_power"),
        ([29, 1, 8], "xfmr_dryer_t4"),
        ([34, 1, 8], "xfmr_filler_t4"),
        ([37, 1, 8], "plant_control"),
        ([39, 1, 8], "plant_power"),
        ([43, 1, 8], "xfmr_test_bench_t4"),
        ([17, 1, 14], "port_item_in"),
        ([19, 1, 14], "port_item_in"),
        ([21, 1, 14], "port_item_in"),
        ([23, 1, 14], "port_fluid_in_t4"),
        ([25, 1, 14], "port_fluid_out_t4"),
        ([3, 1, 14], "port_item_in"),
        ([5, 1, 14], "port_item_in"),
        ([7, 1, 14], "port_item_in"),
        ([9, 1, 14], "port_item_out"),
        ([12, 1, 14], "cleanroom_door"),
        ([12, 2, 14], "cleanroom_door"),
        ([47, 1, 2], "port_energy_t4"),
        ([47, 1, 4], "port_energy_t4"),
        ([47, 1, 8], "port_energy_t4"),
        ([47, 1, 10], "port_energy_t4"),
    ],
};

fn shell([_, y, _]: PrintCell) -> &'static str {
    match y {
        0 | 6 => "plant_roof",
        _ => "plant_wall",
    }
}
