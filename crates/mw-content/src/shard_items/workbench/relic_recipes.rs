//! 探险遗物（饰品）的工作台配方：每一种要先去一类地方拿料，高一级用前一级升上去。

use serde_json::Value;

use super::super::set_recipes::{rows_to_recipes, Row};

const ROWS: &[Row] = &[
    // 吸取戒指：先找磁铁草，再用充能晶升级，末级要外域的裂隙尘。
    (
        "trinket_magnet_ring_1",
        1,
        &[" I ", "IWI", " I "],
        &[("I", "iron_ingot"), ("W", "specialty_magnet_weed")],
    ),
    (
        "trinket_magnet_ring_2",
        1,
        &["WVW", "VRV", "WVW"],
        &[
            ("W", "wire"),
            ("V", "vault_resonite_charged"),
            ("R", "trinket_magnet_ring_1"),
        ],
    ),
    (
        "trinket_magnet_ring_3",
        1,
        &["DDD", "DRD", "DDD"],
        &[("D", "rift_dust"), ("R", "trinket_magnet_ring_2")],
    ),
    // 疾行腰带：打兽皮和鹿角，再打滑翔体，末级要外域的炉渣晶屑。
    (
        "trinket_swift_belt_1",
        1,
        &["HHH", "A A", "HHH"],
        &[("H", "hide"), ("A", "antler")],
    ),
    (
        "trinket_swift_belt_2",
        1,
        &["MFM", "MBM"],
        &[
            ("M", "membrane"),
            ("F", "feather"),
            ("B", "trinket_swift_belt_1"),
        ],
    ),
    (
        "trinket_swift_belt_3",
        1,
        &["CCC", "CBC"],
        &[("C", "cinder_shard"), ("B", "trinket_swift_belt_2")],
    ),
    // 掘进戒指：甲壳、爆震粉、裂隙尘依次升级。
    (
        "trinket_miner_ring_1",
        1,
        &[" K ", "KIK", " K "],
        &[("K", "chitin"), ("I", "iron_ingot")],
    ),
    (
        "trinket_miner_ring_2",
        1,
        &["SSS", "SRS", "SSS"],
        &[("S", "shock_powder"), ("R", "trinket_miner_ring_1")],
    ),
    (
        "trinket_miner_ring_3",
        1,
        &["CDC", "DRD", "CDC"],
        &[
            ("C", "cinder_shard"),
            ("D", "rift_dust"),
            ("R", "trinket_miner_ring_2"),
        ],
    ),
    (
        "trinket_featherfall_charm",
        1,
        &["FMF", " C ", "F F"],
        &[("F", "feather"), ("M", "membrane"), ("C", "cloth")],
    ),
];

/// 缺料或缺产物的那一条跳过。
pub(super) fn relic_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    rows_to_recipes(ROWS, exists)
}
