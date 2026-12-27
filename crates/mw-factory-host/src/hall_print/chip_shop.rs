//! 芯片车间：芯片厂房的起步版，产量是一台光刻机的节拍。北排拉晶、切片、清洗、注入，南排刻蚀、光刻、镀膜。
//! 控制柜和配电柜夹在工位之间，一排连成一组。

use super::{HallPrint, PrintCell};

/// 图纸。
pub(super) const CHIP_SHOP: HallPrint = HallPrint {
    id: "chip_shop",
    terminal_block: "plant_terminal_wafer",
    terminal: [2, 1, 1],
    last: [40, 11, 20],
    shell,
    rooms: Some(rooms),
    fixtures: &[
        ([3, 1, 6], "crystal_puller_t5:south"),
        ([7, 1, 6], "wafer_saw_t5:south"),
        ([10, 1, 6], "plant_control:south"),
        ([13, 1, 6], "wafer_cleaner_t5:south"),
        ([17, 1, 6], "wafer_cleaner_t5:south"),
        ([21, 1, 6], "plant_power:south"),
        ([25, 1, 6], "wafer_implanter_t5:south"),
        ([31, 1, 6], "wafer_implanter_t5:south"),
        ([35, 1, 6], "plant_control:south"),
        ([38, 1, 6], "plant_power:south"),
        ([4, 1, 12], "wafer_etcher_t5"),
        ([8, 1, 12], "wafer_etcher_t5"),
        ([11, 1, 12], "plant_control"),
        ([14, 1, 12], "wafer_stepper_t5"),
        ([18, 1, 12], "plant_power"),
        ([21, 1, 12], "film_coater_t5"),
        ([24, 1, 12], "film_coater_t5"),
        ([27, 1, 12], "plant_control"),
        ([29, 1, 12], "plant_power"),
        ([33, 1, 12], "mask_writer_t5"),
        ([36, 1, 12], "layer_etcher_t5"),
        ([0, 1, 2], "port_item_in"),
        ([0, 1, 14], "port_item_in"),
        ([0, 1, 12], "port_item_in"),
        ([0, 1, 4], "port_fluid_in_t1"),
        ([0, 1, 6], "port_fluid_in_t1"),
        ([0, 1, 8], "port_fluid_in_t1"),
        ([40, 1, 9], "port_item_out"),
        ([40, 1, 2], "port_energy_t5"),
        ([40, 1, 4], "port_energy_t5"),
        ([40, 1, 6], "port_energy_t5"),
        ([0, 1, 10], "air_shower"),
        ([0, 2, 10], "air_shower"),
        ([0, 2, 12], "plant_gauge"),
    ],
};

/// 光刻区从西到东的两道隔墙。
const LITHO: (i32, i32) = (11, 18);

/// 这一列在不在光刻区里，隔墙也算。
fn litho(x: i32) -> bool {
    (LITHO.0..=LITHO.1).contains(&x)
}

/// 南北各两条带形窗，屋顶过道上方一条灯带配一条天窗，两边铺过滤单元，南沿一排排风扇。
/// 光刻机那一段从地板到屋顶都换成黄光区的。
fn shell([x, y, z]: PrintCell) -> &'static str {
    let (pillar, yellow) = (x % 8 == 0, litho(x) && z >= 12);
    match (y, z) {
        (0, 0 | 20) => "concrete",
        (0, _) if yellow => "yellowroom_floor",
        (0, _) => "plant_esd_floor",
        (11, 18) if x % 6 == 2 => "plant_exhaust",
        (11, 13 | 15) if yellow && x % 4 == 2 => "plant_filter_yellow",
        (11, 3 | 5 | 7 | 11 | 13 | 15) if x % 4 == 2 => "plant_filter_t3",
        (11, 17) if yellow && !pillar => "yellowroom_ceiling",
        (11, 9 | 10) if pillar => "plant_roof",
        (11, 9) => "cleanroom_ceiling",
        (11, 10) => "plant_glass",
        (11, _) => "plant_roof",
        (_, 0 | 20) if pillar => "plant_column",
        (3..=5 | 8..=9, 20) if yellow => "yellowroom_window",
        (3..=5 | 8..=9, 0 | 20) => "plant_glass",
        _ if yellow => "yellowroom_wall",
        _ => "cleanroom_wall",
    }
}

/// 光刻区的隔间：两侧通高的防紫外窗，朝过道那面只在设备上方垂下一截，人和料照常进出。
fn rooms([x, y, z]: PrintCell) -> Option<&'static str> {
    let side = (x == LITHO.0 || x == LITHO.1) && z >= 13;
    let front = litho(x) && z == 12 && y >= 7;
    let frame = y == 1 || y == 10 || front && y == 7;
    (side || front).then_some(if frame {
        "yellowroom_wall"
    } else {
        "yellowroom_window"
    })
}
