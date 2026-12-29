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
    "cave_biomes"
    "note_block"
    "glide"
    "copper_golem"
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
        "cave_biomes" => Some(&[
            "moss_layer",
            "azalea_bush",
            "spore_blossom",
            "glow_vine",
            "glow_berry",
            "dripleaf",
            "dripstone_block",
            "dripstone_spike",
            "smooth_basalt",
            "calcite",
            "budding_crystal",
            "crystal_bud_1",
            "crystal_bud_2",
            "crystal_bud_3",
            "crystal_bud_4",
            "soul_shale",
            "chiseled_soul_shale",
            "echo_sensor",
            "echo_shrieker",
            "echo_catalyst",
            "sulfur_rock",
            "cinnabar",
            "potent_sulfur",
            "sulfur_spike",
            "icicle",
            "frost_cluster",
            "brittle_ice",
            "swift_sneak_scroll",
        ]),
        "note_block" => Some(&["note_block"]),
        "glide" => Some(&[
            "wing_membrane",
            "aero_glider",
            "gunpowder",
            "firework_star",
            "firework_rocket_1",
            "firework_rocket_2",
            "firework_rocket_3",
        ]),
        "copper_golem" => Some(&[
            "gold_nugget",
            "gold_ingot",
            "gold_block",
            "honeycomb",
            "carved_pumpkin",
            "trapped_chest",
            "copper_chest",
            "copper_chest_exposed",
            "copper_chest_weathered",
            "copper_chest_oxidized",
            "waxed_copper_chest",
            "waxed_copper_chest_exposed",
            "waxed_copper_chest_weathered",
            "waxed_copper_chest_oxidized",
            "copper_golem_statue",
            "copper_golem_statue_exposed",
            "copper_golem_statue_weathered",
            "copper_golem_statue_oxidized",
            "waxed_copper_golem_statue",
            "waxed_copper_golem_statue_exposed",
            "waxed_copper_golem_statue_weathered",
            "waxed_copper_golem_statue_oxidized",
        ]),
        _ => None,
    }
}
