//! 只在分片数据里保留、不再登记成物品的键。
//!
//! 这些条目和别的物品重复、只是换档位，或升级对象并不存在，玩家永远拿不到
//! （项目主人 2026-12-24 同意删除重复项，物流件按 #4868 删）。
//! 分片数据和作物代号（`base:crop_*`）照旧给规则库读。

/// 作物条目：玩家拿到和种下的是种子与收获物。
const CROPS: &[&str] = &[
    "wheat",
    "rye",
    "rice",
    "maize",
    "carrot",
    "cabbage",
    "potato",
    "bean",
    "pumpkin",
    "tomato",
    "chili",
    "melon",
    "berry",
    "fiber",
    "coffee",
    "tea",
    "hops",
    "grape",
    "cane",
    "flax",
    "bamboo",
    "cactus",
    "glowcap",
    "cocoa",
    "peanut",
    "cucumber",
    "garlic",
    "leek",
    "beet",
    "barley",
    "cotton",
    "sunseed",
    "herb",
    "shroom",
    "ore_iron",
    "ore_copper",
    "ore_tin",
    "ore_lead",
    "ore_zinc",
    "ore_nickel",
    "ore_gold",
];

/// 已有同用途的物品：多用扳手、各材质的剑、分档镰刀、空白蓝图与蓝图纸。
const OTHERS: &[&str] = &["tool_wrench", "tool_sword", "tool_sickle", "blueprint"];

/// 物流里只换档位的主件（面件核心和泵核心只留一种，箱体框架和罐体衬层不再单做），
/// 单品库升级件（单品库没有方块）、只放大数字的箱罐升级件，和没有去处的半成品。
const LOGISTICS: &[&str] = &[
    "route_ledger",
    "overflow_void_kit",
    "filter_card_tag",
    "remote_accessor",
    "remote_window",
    "bench_linked",
    "freq_barrel",
    "transfer_node_fluid",
    "route_bridge",
    "label_plate",
    "gauge_window",
    "drawer_gauge_kit_t0",
    "drawer_gauge_kit_t1",
    "tool_label_key",
    "drawer_trim",
    "filter_card_wear",
    "part_cover_core_t1",
    "part_cover_core_t2",
    "part_cover_core_t3",
    "part_pump_core_t1",
    "part_pump_core_t2",
    "part_pump_core_t3",
    "part_chest_frame_t0",
    "part_chest_frame_t1",
    "part_chest_frame_t2",
    "part_chest_frame_t3",
    "part_tank_liner_t0",
    "part_tank_liner_t1",
    "part_tank_liner_t2",
    "vault_upgrade_t0",
    "vault_upgrade_t1",
    "vault_upgrade_t2",
    "vault_upgrade_t3",
    "vault_upgrade_t4",
    "vault_upgrade_t5",
    "vault_upgrade_t6",
    "chest_upgrade_t0",
    "chest_upgrade_t1",
    "chest_upgrade_t2",
    "tank_upgrade_t0",
    "tank_upgrade_t1",
    "mass_tank_upgrade_t0",
    "mass_tank_upgrade_t1",
    "mass_tank_upgrade_t2",
    "mass_tank_upgrade_t3",
    "mass_tank_upgrade_t4",
    "mass_tank_upgrade_t5",
    "mass_tank_upgrade_t6",
    "barrel_expander",
    "conduit_speed_kit",
    "part_barrel_stave",
    "part_link_tab",
    "link_tab_item",
    "link_tab_fluid",
    "part_relay_antenna",
    "part_signal_port",
    "part_longhaul_core",
];

/// 模块工具里和铸造台重复的样板、铸模，以及没有来源和去处的碎片。
const TOOLING: &[&str] = &[
    "pattern_mattock",
    "pattern_cleaver",
    "mold_mattock",
    "mold_cleaver",
    "tool_shard",
];

/// 蜂和基因线清掉的空壳：含矿作物只在温室里按品种种下，种子物品没有用处；母蜂、
/// 草编蜂窝和不分地形的野蜂巢各有实物顶替；品系模板和性状读取器的功能在实验室终端页面里。
const BIO: &[&str] = &[
    "seed_ore_iron",
    "seed_ore_copper",
    "seed_ore_tin",
    "seed_ore_lead",
    "seed_ore_zinc",
    "seed_ore_nickel",
    "seed_ore_gold",
    "bee_princess",
    "wild_mushroom_patch",
    "skep",
    "wild_hive",
    "strain_template",
    "tool_genome_scanner",
];

/// 电力线里没有对应规则、功能已在别处的件（#4867）：读数和改设置都在设备窗口与电网计量表里，
/// 叶轮装上即用、不结垢，储能柜和一次性电池没有要接的东西。
const POWER: &[&str] = &[
    "battery_charge_slot",
    "capacitor_pack_t3",
    "cooling_jacket",
    "grid_scanner",
    "cell_disposable_t0",
    "rotor_puller",
    "gauge_probe",
    "power_goggles",
    "config_card",
    "descaling_brush",
];

/// 涂色、蓝图、灯具里和现有功能重复的：染料与涂料、蓝图、接电的灯已经做了这些事。
const DUPLICATES: &[&str] = &[
    "brush_paint",
    "glow_brush",
    "spray_can",
    "scraper",
    "paint_uv",
    "chalk",
    "blueprint_sheet",
    "blueprint_scanner",
    "blueprint_book",
    "lamp_bulb",
    "filament",
    "mantle",
    "floodlight_fuel",
];

/// 背后的功能没有做、做了也和现有物品重复的：换外观的刻刀、书信、喷灯和它的背包
/// 液罐；荧光灯和吸顶灯、灯带只差耗电数字。
const UNBUILT: &[&str] = &[
    "chisel",
    "letter",
    "blowtorch",
    "canister_copper",
    "fluorescent_tube",
    "fluorescent_panel",
];

/// 键在 [`UNBUILT`] 里：连方块形态也不登记。
pub(crate) fn is_unbuilt(key: &str) -> bool {
    UNBUILT.contains(&key)
}

// 实际奖励袋、成就走经济系统的玩家记录。任务书已有提交与观察入口。
// 没有交互的房间标记和设备只保留旧世界的方块编号。
pub(crate) const VAULT_LEGACY: &[&str] = &[
    "exchange_machine",
    "notice_board",
    "pattern_chest",
    "quest_observe_station",
    "quest_submit_station",
    "reward_bag_boost",
    "reward_bag_t1",
    "reward_bag_t2",
    "reward_bag_t3",
    "reward_bag_t4",
    "trophy_challenge_low_energy",
    "trophy_challenge_no_area_builder",
    "trophy_drill_max",
    "trophy_first_blueprint",
    "trophy_first_elite",
    "trophy_first_hover",
    "trophy_first_structure",
    "trophy_first_vault",
    "trophy_output_record",
    "trophy_shield_block",
    "trophy_tier_t1",
    "trophy_tier_t2",
    "trophy_tier_t3",
    "trophy_tier_t4",
    "trophy_tier_t5",
    "trophy_tier_t6",
    "vault_room_circuit",
    "vault_room_sequence",
    "vault_room_sweep",
];

/// 全部停用键；设计清单的验收把它们仍算作登记过。
pub fn retired_keys() -> impl Iterator<Item = String> {
    CROPS.iter().map(|crop| format!("crop_{crop}")).chain(
        OTHERS
            .iter()
            .chain(LOGISTICS)
            .chain(TOOLING)
            .chain(BIO)
            .chain(POWER)
            .chain(DUPLICATES)
            .chain(UNBUILT)
            .chain(VAULT_LEGACY)
            .map(|key| (*key).to_owned()),
    )
}

/// 删掉的物流件里原本带方块的，方块也不再登记。
pub(crate) fn is_retired_logistics(key: &str) -> bool {
    LOGISTICS.contains(&key)
}

pub(super) fn is_retired(key: &str) -> bool {
    OTHERS.contains(&key)
        || LOGISTICS.contains(&key)
        || TOOLING.contains(&key)
        || BIO.contains(&key)
        || POWER.contains(&key)
        || DUPLICATES.contains(&key)
        || UNBUILT.contains(&key)
        || VAULT_LEGACY.contains(&key)
        || key
            .strip_prefix("crop_")
            .is_some_and(|crop| CROPS.contains(&crop))
}
