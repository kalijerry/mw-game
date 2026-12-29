//! 树叶掉什么：树苗和果子的对照表。

/// `(树叶, 能掉的树苗)`。
pub const LEAF_SAPLINGS: [(&str, &str); 16] = [
    ("base:leaves", "sapling_oak"),
    ("base:leaves_violet", "sapling_oak"),
    ("base:leaves_rain", "sapling_oak"),
    ("base:leaves_birch", "sapling_birch"),
    ("base:leaves_golden", "sapling_birch"),
    ("base:leaves_pine", "sapling_pine"),
    ("base:leaves_redwood", "sapling_pine"),
    ("base:leaves_steam", "sapling_steam"),
    ("base:leaves_resin", "sapling_resin"),
    ("base:leaves_nut", "sapling_nut"),
    ("base:leaves_citrus", "sapling_citrus"),
    ("base:leaves_maple", "sapling_maple"),
    ("base:leaves_giant", "sapling_giant"),
    ("base:leaves_fruit", "sapling_fruit"),
    ("base:leaves_frost", "sapling_frost"),
    ("base:leaves_palm", "sapling_palm"),
];

/// `(树叶, 上面结的果)`：拆树叶时果子比树苗常见。
pub const LEAF_FRUIT: [(&str, &str); 3] = [
    ("base:leaves_nut", "nut"),
    ("base:leaves_citrus", "citrus"),
    ("base:leaves_fruit", "wild_fruit"),
];

/// 需主手剪刀才能完整回收的原植物（与普通清理掉落互斥）。
pub const SHEARS_HARVEST: [&str; 18] = [
    "base:leaves",
    "base:leaves_violet",
    "base:leaves_rain",
    "base:leaves_birch",
    "base:leaves_golden",
    "base:leaves_pine",
    "base:leaves_redwood",
    "base:leaves_steam",
    "base:leaves_resin",
    "base:leaves_nut",
    "base:leaves_citrus",
    "base:leaves_maple",
    "base:leaves_giant",
    "base:leaves_fruit",
    "base:leaves_frost",
    "base:leaves_palm",
    "base:grass_tuft",
    "base:tall_grass",
];

/// 能藏着野生麦种的草。
pub const SEED_GRASS: [&str; 2] = ["base:grass_tuft", "base:tall_grass"];

/// 草里另外藏着的其他作物种子。
#[rustfmt::skip]
pub const WILD_SEEDS: [&str; 32] = [
    "seed_rye", "seed_rice", "seed_maize", "seed_carrot",
    "seed_cabbage", "seed_potato", "seed_bean", "seed_pumpkin",
    "seed_tomato", "seed_chili", "seed_melon", "seed_berry",
    "seed_coffee", "seed_tea", "seed_hops", "seed_grape",
    "seed_cane", "seed_flax", "seed_bamboo", "seed_cactus",
    "seed_glowcap", "seed_cocoa", "seed_peanut", "seed_cucumber",
    "seed_garlic", "seed_leek", "seed_beet", "seed_barley",
    "seed_cotton", "seed_sunseed", "seed_herb", "seed_shroom",
];

/// 嫁接刀从树叶上取苗：必出这棵树的树苗。不是树叶或物品表里没有树苗时返回 `None`。
pub fn graft_sapling(items: &mw_items::ItemRegistry, block: &str) -> Option<&'static str> {
    let (_, sapling) = LEAF_SAPLINGS.iter().find(|(leaf, _)| *leaf == block)?;
    items.id(sapling).map(|_| *sapling)
}

/// 保苗规则下必出树苗的格子：`x + z + 3y` 被 11 整除。按坐标固定，
/// 玩家种出的橡树、白桦和松树树冠里任何位置都至少有两格（见 `mw-actions` 的 `sapling_floor` 测试），
/// 所以同一处反复种也不会断苗。不是树叶或物品表里没有树苗时返回 `None`。
pub fn floor_sapling(
    items: &mw_items::ItemRegistry,
    block: &str,
    [x, y, z]: [mw_world::Coord; 3],
) -> Option<&'static str> {
    let sum = i128::from(x) + i128::from(z) + 3 * i128::from(y);
    (sum.rem_euclid(11) == 0)
        .then(|| graft_sapling(items, block))
        .flatten()
}

/// 一格方块没了（玩家拆的、枯萎的、失去支撑的）在固定掉落之外再给的东西：
/// [`crate::mapping::bonus_drop`]，开了保苗规则（`floor`）时保苗格另补一株树苗。
/// 果树叶这一格本来掉果子时两样都给。所有结算树叶的地方都走这里。
pub fn leaf_bonus(
    items: &mw_items::ItemRegistry,
    block: &str,
    pos: [mw_world::Coord; 3],
    floor: bool,
) -> impl Iterator<Item = &'static str> {
    let bonus = crate::mapping::bonus_drop(items, block, pos);
    let extra = floor
        .then(|| floor_sapling(items, block, pos))
        .flatten()
        .filter(|sapling| bonus != Some(*sapling));
    bonus.into_iter().chain(extra)
}

/// 嫁接刀偶尔另得一株原生木树苗（种不下去，是谐能的料）。
pub const NATIVE_SAPLING: &str = "sapling";

/// 这一格树叶嫁接时是否另得原生木树苗：约二十分之一，由坐标决定，重放不变。
pub fn graft_native(
    items: &mw_items::ItemRegistry,
    pos: [mw_world::Coord; 3],
) -> Option<&'static str> {
    let mixed = pos.iter().fold(0x6a09_e667_f3bc_c909_u64, |h, &v| {
        (h ^ u64::from(mw_world::hash_bits(v))).wrapping_mul(0x9e37_79b9_7f4a_7c15)
    });
    items.id(NATIVE_SAPLING)?;
    ((mixed >> 32) % 20 == 0).then_some(NATIVE_SAPLING)
}
