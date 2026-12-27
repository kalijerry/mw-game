//! 纺织车间：北边一根天轴带着梳棉、细纱、并捻、动力织机和宽幅织机，一字排开，背后贴柜子；
//! 漂白机单独放在东头，离梳棉机远远的。

use super::{HallPrint, PrintCell};

/// 图纸。
pub(super) const TEXTILE_SHOP: HallPrint = HallPrint {
    id: "textile_shop",
    terminal_block: "plant_terminal_textile",
    terminal: [2, 1, 1],
    last: [34, 6, 16],
    shell,
    rooms: None,
    fixtures: &[
        ([3, 1, 3], "textile_card_t3"),
        ([7, 1, 3], "textile_frame_t3"),
        ([11, 1, 3], "textile_doubler_t3"),
        ([14, 1, 3], "textile_loom_t3"),
        ([18, 1, 3], "textile_wide_loom_t3"),
        ([3, 1, 6], "plant_control"),
        ([4, 1, 6], "plant_power"),
        ([17, 1, 6], "plant_power"),
        ([18, 1, 6], "plant_control"),
        ([29, 1, 9], "textile_bleach_vat_t3"),
        ([28, 1, 12], "plant_control"),
        ([29, 1, 12], "plant_power"),
        ([0, 1, 2], "port_item_in"),
        ([0, 1, 4], "port_item_in"),
        ([0, 1, 6], "port_item_in"),
        ([0, 1, 9], "port_fluid_in_t4"),
        ([34, 1, 2], "port_item_out"),
        ([34, 1, 4], "port_energy_t4"),
        ([34, 1, 6], "port_energy_t4"),
        ([10, 1, 0], "door_steel"),
        ([10, 2, 0], "door_steel"),
    ],
};

/// 木色墙板配钢柱，一圈带形窗，屋顶两台排风扇。
fn shell([x, y, z]: PrintCell) -> &'static str {
    let pillar = x % 17 == 0;
    match (y, z) {
        (0, _) => "concrete",
        (6, 8) if x == 8 || x == 26 => "plant_exhaust",
        (6, _) => "plant_roof",
        (_, 0 | 16) if pillar => "plant_column",
        (3..=4, _) => "plant_window_band",
        _ => "plant_wall",
    }
}
