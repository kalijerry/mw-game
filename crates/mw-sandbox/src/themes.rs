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
    "wax"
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
    "camping"
    "jukebox"
    "portable_storage"
    "fishing_loot"
    "copper_golem"
};

mod tool_group;
pub(crate) use tool_group::tool_group;
