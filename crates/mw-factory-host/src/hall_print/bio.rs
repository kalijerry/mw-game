//! 生物制造车间：北排灭菌、扩培、发酵、离心和层析，南排接种、灌流、检测和接合；顶上一排过滤单元、
//! 一排排风扇。进料和四路流体在西墙，出料、废液和接电在东墙。

use super::{HallPrint, PrintCell};

/// 图纸。
pub(super) const BIO_SHOP: HallPrint = HallPrint {
    id: "bio_shop",
    terminal_block: "plant_terminal_bio",
    terminal: [1, 1, 1],
    last: [22, 7, 18],
    shell,
    rooms: None,
    fixtures: &[
        ([6, 1, 6], "bio_sterilizer"),
        ([8, 1, 6], "bio_seed_tank"),
        ([10, 1, 6], "bio_fermenter"),
        ([13, 1, 6], "bio_centrifuge"),
        ([15, 1, 6], "bio_chromatograph"),
        ([6, 1, 5], "plant_control"),
        ([8, 1, 5], "plant_power"),
        ([11, 1, 4], "plant_pump"),
        ([15, 1, 2], "plant_loader"),
        ([18, 1, 5], "plant_control"),
        ([20, 1, 5], "plant_power"),
        ([6, 1, 13], "bio_seeder"),
        ([9, 1, 13], "bio_perfusion"),
        ([12, 1, 13], "bio_inspector"),
        ([14, 1, 13], "bio_bonder"),
        ([6, 1, 12], "plant_control"),
        ([8, 1, 12], "plant_power"),
        ([11, 1, 11], "plant_pump"),
        ([15, 1, 9], "plant_loader"),
        ([0, 1, 4], "port_item_in"),
        ([22, 1, 4], "port_item_out"),
        ([0, 1, 7], "port_fluid_in_t4"),
        ([0, 1, 9], "port_fluid_in_t4"),
        ([0, 1, 11], "port_fluid_in_t4"),
        ([0, 1, 13], "port_fluid_in_t4"),
        ([22, 1, 9], "port_fluid_out_t4"),
        ([22, 1, 13], "port_fluid_out_t4"),
        ([22, 1, 6], "port_energy_t6"),
        ([22, 1, 11], "port_energy_t6"),
        ([20, 1, 18], "cleanroom_door"),
        ([20, 2, 18], "cleanroom_door"),
    ],
};

/// 屋顶隔行铺过滤单元，中间过道上方开排风扇，南墙开一条玻璃带。
fn shell([x, y, z]: PrintCell) -> &'static str {
    match y {
        0 => "cleanroom_panel",
        7 if z == 9 && x % 4 == 2 => "plant_exhaust",
        7 if z % 3 == 1 => "plant_filter_t2",
        7 => "plant_roof",
        3..=4 if z == 18 && x % 8 != 0 => "plant_glass",
        _ if x % 8 == 0 && z % 9 == 0 => "plant_column",
        _ => "plant_wall",
    }
}
