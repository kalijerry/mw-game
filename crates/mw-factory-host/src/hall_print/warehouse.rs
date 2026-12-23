//! 立体仓库：一间小库房。正中是堆垛机和身后 12 格长的巷道，两侧各一面 6 层货架，共 144 格货位；
//! 操作台在进门处，它背后的墙里穿一段线缆，外面接电。

use super::{HallPrint, PrintCell};

/// 图纸。终端就是操作台。
pub(super) const WAREHOUSE: HallPrint = HallPrint {
    id: "warehouse",
    terminal_block: "warehouse_desk_t4",
    terminal: [5, 1, 1],
    last: [6, 8, 15],
    shell,
    rooms: None,
    fixtures: &FIXTURES,
};

const RACKS: usize = 144;
const OTHERS: usize = 4;

/// 堆垛机、穿墙线缆、两格高的门，再加两面货架。
const FIXTURES: [(PrintCell, &str); OTHERS + RACKS] = {
    let mut out = [([3, 1, 2], "stacker_crane_t4"); OTHERS + RACKS];
    out[1] = ([6, 1, 1], "cable_t4");
    out[2] = ([1, 1, 0], "door_steel");
    out[3] = ([1, 2, 0], "door_steel");
    let mut i = 0;
    while i < RACKS {
        let side = if i < RACKS / 2 { 2 } else { 4 };
        let n = i % (RACKS / 2);
        let at = [side, 1 + (n / 12) as i32, 3 + (n % 12) as i32];
        out[OTHERS + i] = (at, "high_rack_t4");
        i += 1;
    }
    out
};

/// 地板、墙和屋顶；屋顶开一排采光窗。
fn shell([x, y, z]: PrintCell) -> &'static str {
    match y {
        8 if x == 3 && z % 3 == 1 => "plant_glass",
        8 => "plant_roof",
        0 => "plant_wall",
        _ if (x == 0 || x == 6) && (z == 0 || z == 15) => "plant_column",
        _ => "plant_wall",
    }
}
