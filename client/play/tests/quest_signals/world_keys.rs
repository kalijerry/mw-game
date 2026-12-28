//! 任务条件能指向的生物和维度键名。

/// 和生物、维度、上报计数有关的默认任务出现时，在这里登记键名。
pub const MOBS: &[&str] = &[
    "mob_wanderer",
    "mob_wanderer_ranged",
    "mob_shocker",
    "mob_blinker",
    "rift_sentinel",
    "sanctum_warden",
    "fauna_hare",
    "fauna_boar",
    "fauna_sika_deer",
    "fauna_snow_elk",
    "fauna_badger",
    "fauna_beaver",
    "fauna_pheasant",
    "fauna_turkey",
    "fauna_squirrel",
    "fauna_marmot",
    "fauna_brown_bear",
    "fauna_black_bear",
    "fauna_polar_bear",
    "fauna_panda",
    "fauna_emu",
    "fauna_ostrich",
    "fauna_peacock",
];
pub const DIMENSIONS: &[&str] = &[
    "base:near",
    "base:far",
    "base:deep",
    "base:reef",
    "base:cinder_rift",
    "base:void_sanctum",
];
