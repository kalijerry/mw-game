//! 水力石磨：要水车（或风轮）直接带动或经传动轴带动的快磨（数量与工时暂定）。
//!
//! 磨的东西和磨坊一样，粮食和矿共用；比磨坊快一倍，每批多出一份。

use super::early::{made, Made};

const WATER_MILL: &str = "water_mill";
const MILL_MS: u64 = 1_500;

/// 投料、用量、产出、产量、带不带麸皮。
const ROWS: [(&str, u32, &str, u32, bool); 8] = [
    ("produce_wheat", 4, "flour_wheat", 5, true),
    ("produce_rye", 4, "flour_rye", 5, true),
    ("produce_rice", 4, "flour_rice", 5, true),
    ("produce_maize", 4, "flour_maize", 5, true),
    ("produce_barley", 4, "flour_barley", 5, true),
    ("copper_ore", 4, "copper_dust", 6, false),
    ("iron_ore", 4, "iron_dust", 6, false),
    ("bone", 1, "bone_meal", 4, false),
];

/// 本文件的工位配方。
pub(super) fn station_rows() -> Vec<Made> {
    ROWS.iter()
        .map(|&(input, n, output, count, bran)| {
            let tag = format!("water_{input}");
            let mut row = made(tag, WATER_MILL, &[(input, n)], (output, count), MILL_MS);
            row.side = bran.then_some(("bran", 1));
            row
        })
        .collect()
}
