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
    "paper"
    "display_frame"
    "cartography"
    "transport_auto"
    "mobility"
    "emitters"
    "surface_biomes"
    "signal_extra"
    "connectors"
    "brewing"
    "composter"
    "bone"
    "bone_meal"
    "base_wheat"
    "base_crops"
    "base_saplings_core"
    "base_saplings_extra"
    "base_world_flora"
    "tactical_arms"
    "dyes_extra"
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
        "brewing" => Some(&["brewing_stand", "cauldron", "glass_bottle", "water_bottle"]),
        "paper" => Some(&["paper"]),
        "display_frame" => Some(&["display_frame"]),
        "cartography" => Some(&[
            "cartography_table",
            "lodestone",
            "compass",
            "recovery_compass",
            "clock",
            "spyglass",
            "empty_map",
            "filled_map",
            "banner_white",
            "banner_black",
            "banner_red",
            "banner_orange",
            "banner_yellow",
            "banner_green",
            "banner_blue",
            "banner_violet",
        ]),
        "transport_auto" => Some(&[
            "rail_detector",
            "rail_activator",
            "cart_chest",
            "cart_hopper",
            "cart_furnace",
            "cart_tnt",
        ]),
        "mobility" => Some(&["warp_pearl"]),
        "emitters" => Some(&["observer", "dispenser", "dropper"]),
        "surface_biomes" => Some(&[
            "coral_block_live",
            "coral_block_dead",
            "coral_fan",
            "sea_lantern_bud",
            "bamboo_stalk",
            "mangrove_root",
            "mud_block",
            "water_lily_pad",
            "firefly_shrub",
            "terracotta_red",
            "terracotta_ochre",
            "terracotta_umber",
            "leaves_blossom",
            "petal_carpet",
            "mycelium_turf",
            "giant_shroom_cap",
            "giant_shroom_stem",
            "log_pale",
            "leaves_pale",
            "pale_moss",
            "pale_hanging_moss",
            "pale_eyebloom",
            "pale_heart",
            "resin_block",
            "leaves_autumn_red",
            "leaves_autumn_orange",
            "leaves_autumn_yellow",
            "bounce_fungus_small",
            "bounce_fungus_large",
            "bounce_fungus_stew",
            "red_shrub",
            "leaf_litter",
            "wildflower_cluster",
            "tall_dry_grass",
        ]),
        "signal_extra" => Some(&[
            "signal_block",
            "copper_bulb",
            "copper_bulb_exposed",
            "copper_bulb_weathered",
            "copper_bulb_oxidized",
            "pressure_plate_stone",
            "pressure_plate_light",
            "pressure_plate_heavy",
            "tripwire_hook",
            "tripwire",
            "trapped_chest",
            "iron_door",
            "iron_trapdoor",
            "vibration_sensor",
            "tuned_vibration_sensor",
            "signal_resonance_crystal",
        ]),
        "connectors" => Some(&["stone_wall", "iron_bars", "chain"]),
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
        "tactical_arms" => Some(&["heavy_mace", "wind_charge", "undying_totem"]),
        "dyes_extra" => Some(&[
            "dye_light_gray",
            "dye_gray",
            "dye_brown",
            "dye_light_blue",
            "dye_pink",
        ]),
        _ => None,
    }
}
