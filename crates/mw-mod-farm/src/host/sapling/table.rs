//! 树苗名单。

use mw_worldgen::land::Species;

/// `(树苗方块, 原木方块, 树叶方块, 树种)`。树苗的物品名是方块名去掉 `base:`。
pub(super) const SAPLINGS: [(&str, &str, &str, Species); 12] = [
    ("base:sapling_oak", "base:log", "base:leaves", Species::Oak),
    (
        "base:sapling_birch",
        "base:log_birch",
        "base:leaves_birch",
        Species::Birch,
    ),
    (
        "base:sapling_pine",
        "base:log_pine",
        "base:leaves_pine",
        Species::Pine,
    ),
    (
        "base:sapling_steam",
        "base:log_steam",
        "base:leaves_steam",
        Species::Steam,
    ),
    (
        "base:sapling_resin",
        "base:log",
        "base:leaves_resin",
        Species::Resin,
    ),
    (
        "base:sapling_nut",
        "base:log_nut",
        "base:leaves_nut",
        Species::Nut,
    ),
    (
        "base:sapling_citrus",
        "base:log_citrus",
        "base:leaves_citrus",
        Species::Citrus,
    ),
    (
        "base:sapling_maple",
        "base:log_maple",
        "base:leaves_maple",
        Species::Maple,
    ),
    (
        "base:sapling_giant",
        "base:log_giant",
        "base:leaves_giant",
        Species::Giant,
    ),
    (
        "base:sapling_fruit",
        "base:log_fruit",
        "base:leaves_fruit",
        Species::Fruit,
    ),
    (
        "base:sapling_frost",
        "base:log_frost",
        "base:leaves_frost",
        Species::Frost,
    ),
    (
        "base:sapling_palm",
        "base:log_palm",
        "base:leaves_palm",
        Species::Palm,
    ),
];
