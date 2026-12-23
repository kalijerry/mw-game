//! 树苗名单。

use mw_worldgen::land::Species;

/// `(树苗方块, 原木方块, 树叶方块, 树种)`。树苗的物品名是方块名去掉 `base:`。
pub(super) const SAPLINGS: [(&str, &str, &str, Species); 5] = [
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
];
