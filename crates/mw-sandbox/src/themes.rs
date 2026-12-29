//! 物品与配方清单，按主题分文件。加物品只改所属主题的那一个文件，不用改任何数量。
//!
//! 每个文件有三段：`items` 是物品，`recipes` 是配方，`sources` 写明没有配方的物品从哪里来。

macro_rules! themes {
    ($($name:literal)*) => {
        &[$(($name, include_str!(concat!("../data/themes/", $name, ".json")))),*]
    };
}

/// 各主题的名称与文件内容。按这里的顺序合并并分配编号；新主题接在末尾。
pub const THEMES: &[(&str, &str)] = themes! {
    "basics"
    "wild"
    "home"
    "biome"
    "storage"
    "tools"
    "blast"
    "automation"
    "transport"
    "fishing"
    "signal"
    "camp"
    "building"
    "casting"
    "village"
    "glass"
    "armor"
    "flora"
    "archery"
    "ice"
    "kitchen"
    "enchant"
    "mainline"
    "omni"
    "specialty"
    "swords"
    "hoes"
    "wooden_shield"
    "blast_furnace"
    "smoker"
    "anvil"
    "pack_upgrades"
    "hammers"
    "preserve"
    "assay"
    "warden"
    "ruins"
    "hull"
    "pistons"
    "composter"
    "bone"
    "bone_meal"
    "base_wheat"
    "base_crops"
    "base_saplings_core"
    "base_saplings_extra"
    "base_world_flora"
};

// 农耕、战斗和工厂包可能已各自登记工具或锻砧。等它们完成登记后再补缺，保留历史编号。
pub(crate) fn tool_group(theme: &str) -> Option<&'static [&'static str]> {
    match theme {
        "swords" => Some(&["wooden_sword", "stone_sword", "copper_sword", "iron_sword"]),
        "hoes" => Some(&["wooden_hoe", "stone_hoe", "copper_hoe", "iron_hoe"]),
        "wooden_shield" => Some(&["shield_wood"]),
        "blast_furnace" => Some(&["blast_furnace"]),
        "smoker" => Some(&["smoker"]),
        "anvil" => Some(&["anvil"]),
        // 末尾新增的主题走这里，排在上面几组之后，不挪动它们的编号。
        "pack_upgrades" => Some(&[
            "pack_up_pickup",
            "pack_up_magnet",
            "pack_up_feed",
            "pack_up_refill",
            "pack_up_deposit",
            "pack_up_compact",
        ]),
        "ruins" => Some(&["ruin_trace", "ruin_pattern"]),
        "hammers" => Some(&["copper_hammer", "iron_hammer"]),
        "preserve" => Some(&[
            "smoked_meat",
            "salted_meat",
            "salted_fish",
            "smoked_fish",
            "dried_berry",
            "dried_mushroom",
        ]),
        "assay" => Some(&["streak_plate"]),
        "warden" => Some(&["echo_shard", "echo_plate", "echo_pick", "echo_chestplate"]),
        "hull" => Some(&[
            "iron_hull_riveted",
            "iron_hull_welded",
            "steel_hull_riveted",
            "steel_hull_welded",
            "hull_hammer",
            "welding_torch",
        ]),
        "pistons" => Some(&["piston", "sticky_piston", "slime_block", "honey_block"]),
        "composter" => Some(&["composter"]),
        "bone" => Some(&["bone"]),
        "bone_meal" => Some(&["bone_meal"]),
        "base_wheat" => Some(&["seed_wheat", "produce_wheat", "bread"]),
        "base_crops" => Some(&[
            "seed_carrot",
            "produce_carrot",
            "seed_potato",
            "produce_potato",
            "seed_beet",
            "produce_beet",
            "seed_pumpkin",
            "produce_pumpkin",
            "seed_melon",
            "produce_melon",
            "seed_cane",
            "produce_cane",
            "seed_bamboo",
            "produce_bamboo",
        ]),
        "base_world_flora" => Some(&[
            "glow_berry",
            "kelp",
            "moss_block",
            "mycelium",
            "trunk_fungus",
            "melon",
            "pumpkin",
        ]),
        "base_saplings_core" => Some(&[
            "sapling_oak",
            "sapling_birch",
            "sapling_pine",
            "sapling_steam",
        ]),
        "base_saplings_extra" => Some(&[
            "sapling_resin",
            "sapling_nut",
            "sapling_citrus",
            "sapling_maple",
            "sapling_giant",
            "sapling_fruit",
            "sapling_frost",
            "sapling_palm",
        ]),
        _ => None,
    }
}
