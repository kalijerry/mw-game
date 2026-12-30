//! 30 条核心游戏规则的静态定义表，从 `spec.rs` 拆出以保持单文件 ≤ 300 行。

use super::{RuleGroup, RuleKind, RuleSpec};

const fn b(
    name: &'static str,
    group: RuleGroup,
    default: bool,
    label_key: &'static str,
) -> RuleSpec {
    RuleSpec {
        name,
        group,
        kind: RuleKind::Bool(default),
        label_key,
    }
}

const fn i(
    name: &'static str,
    group: RuleGroup,
    default: u32,
    min: u32,
    max: u32,
    label_key: &'static str,
) -> RuleSpec {
    RuleSpec {
        name,
        group,
        kind: RuleKind::Int { default, min, max },
        label_key,
    }
}

/// 首批 30 条核心游戏规则的完整定义表。
pub const RULE_SPECS: [RuleSpec; 30] = [
    b(
        "keepInventory",
        RuleGroup::Survival,
        false,
        "ui.title.gamerules.keep_inventory",
    ),
    b(
        "naturalRegeneration",
        RuleGroup::Survival,
        true,
        "ui.title.gamerules.natural_regeneration",
    ),
    i(
        "playersSleepingPercentage",
        RuleGroup::Survival,
        100,
        0,
        100,
        "ui.title.gamerules.players_sleeping_percentage",
    ),
    b(
        "doImmediateRespawn",
        RuleGroup::Survival,
        false,
        "ui.title.gamerules.do_immediate_respawn",
    ),
    i(
        "spawnRadius",
        RuleGroup::Survival,
        10,
        0,
        1024,
        "ui.title.gamerules.spawn_radius",
    ),
    b(
        "doInsomnia",
        RuleGroup::Survival,
        true,
        "ui.title.gamerules.do_insomnia",
    ),
    b(
        "doDaylightCycle",
        RuleGroup::World,
        true,
        "ui.title.gamerules.do_daylight_cycle",
    ),
    b(
        "doWeatherCycle",
        RuleGroup::World,
        true,
        "ui.title.gamerules.do_weather_cycle",
    ),
    b(
        "doMobSpawning",
        RuleGroup::World,
        true,
        "ui.title.gamerules.do_mob_spawning",
    ),
    b(
        "mobGriefing",
        RuleGroup::World,
        true,
        "ui.title.gamerules.mob_griefing",
    ),
    b(
        "doFireTick",
        RuleGroup::World,
        true,
        "ui.title.gamerules.do_fire_tick",
    ),
    i(
        "randomTickSpeed",
        RuleGroup::World,
        3,
        0,
        4096,
        "ui.title.gamerules.random_tick_speed",
    ),
    i(
        "maxEntityCramming",
        RuleGroup::World,
        24,
        0,
        256,
        "ui.title.gamerules.max_entity_cramming",
    ),
    b(
        "doPatrolSpawning",
        RuleGroup::World,
        true,
        "ui.title.gamerules.do_patrol_spawning",
    ),
    b(
        "doTraderSpawning",
        RuleGroup::World,
        true,
        "ui.title.gamerules.do_trader_spawning",
    ),
    b(
        "lavaSourceConversion",
        RuleGroup::World,
        false,
        "ui.title.gamerules.lava_source_conversion",
    ),
    b(
        "waterSourceConversion",
        RuleGroup::World,
        true,
        "ui.title.gamerules.water_source_conversion",
    ),
    b(
        "tntExplodes",
        RuleGroup::World,
        true,
        "ui.title.gamerules.tnt_explodes",
    ),
    b(
        "spectatorsGenerateChunks",
        RuleGroup::World,
        true,
        "ui.title.gamerules.spectators_generate_chunks",
    ),
    b(
        "doTileDrops",
        RuleGroup::Drops,
        true,
        "ui.title.gamerules.do_tile_drops",
    ),
    b(
        "doMobLoot",
        RuleGroup::Drops,
        true,
        "ui.title.gamerules.do_mob_loot",
    ),
    b("pvp", RuleGroup::Damage, true, "ui.title.gamerules.pvp"),
    b(
        "fallDamage",
        RuleGroup::Damage,
        true,
        "ui.title.gamerules.fall_damage",
    ),
    b(
        "fireDamage",
        RuleGroup::Damage,
        true,
        "ui.title.gamerules.fire_damage",
    ),
    b(
        "drowningDamage",
        RuleGroup::Damage,
        true,
        "ui.title.gamerules.drowning_damage",
    ),
    b(
        "freezeDamage",
        RuleGroup::Damage,
        true,
        "ui.title.gamerules.freeze_damage",
    ),
    b(
        "showDeathMessages",
        RuleGroup::Interface,
        true,
        "ui.title.gamerules.show_death_messages",
    ),
    b(
        "commandBlockOutput",
        RuleGroup::Interface,
        true,
        "ui.title.gamerules.command_block_output",
    ),
    b(
        "reducedDebugInfo",
        RuleGroup::Interface,
        false,
        "ui.title.gamerules.reduced_debug_info",
    ),
    b(
        "locatorBar",
        RuleGroup::Interface,
        true,
        "ui.title.gamerules.locator_bar",
    ),
];
