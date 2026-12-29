//! 建档游戏规则面板的 30 条静态规则表。

use super::{GameruleGroup, GameruleKind, GameruleSpec};

const fn b(
    name: &'static str,
    group: GameruleGroup,
    default: bool,
    label_key: &'static str,
) -> GameruleSpec {
    GameruleSpec {
        name,
        group,
        kind: GameruleKind::Bool(default),
        label_key,
    }
}

const fn i(
    name: &'static str,
    group: GameruleGroup,
    default: u32,
    min: u32,
    max: u32,
    label_key: &'static str,
) -> GameruleSpec {
    GameruleSpec {
        name,
        group,
        kind: GameruleKind::Int { default, min, max },
        label_key,
    }
}

/// 建档面板展示的 30 条核心规则，与 `mw_cheats::RULE_SPECS` 保持一致。
pub const GAMERULE_SPECS: [GameruleSpec; 30] = [
    b(
        "keepInventory",
        GameruleGroup::Survival,
        false,
        "ui.title.gamerules.keep_inventory",
    ),
    b(
        "naturalRegeneration",
        GameruleGroup::Survival,
        true,
        "ui.title.gamerules.natural_regeneration",
    ),
    i(
        "playersSleepingPercentage",
        GameruleGroup::Survival,
        100,
        0,
        100,
        "ui.title.gamerules.players_sleeping_percentage",
    ),
    b(
        "doImmediateRespawn",
        GameruleGroup::Survival,
        false,
        "ui.title.gamerules.do_immediate_respawn",
    ),
    i(
        "spawnRadius",
        GameruleGroup::Survival,
        10,
        0,
        1024,
        "ui.title.gamerules.spawn_radius",
    ),
    b(
        "doInsomnia",
        GameruleGroup::Survival,
        true,
        "ui.title.gamerules.do_insomnia",
    ),
    b(
        "doDaylightCycle",
        GameruleGroup::World,
        true,
        "ui.title.gamerules.do_daylight_cycle",
    ),
    b(
        "doWeatherCycle",
        GameruleGroup::World,
        true,
        "ui.title.gamerules.do_weather_cycle",
    ),
    b(
        "doMobSpawning",
        GameruleGroup::World,
        true,
        "ui.title.gamerules.do_mob_spawning",
    ),
    b(
        "mobGriefing",
        GameruleGroup::World,
        true,
        "ui.title.gamerules.mob_griefing",
    ),
    b(
        "doFireTick",
        GameruleGroup::World,
        true,
        "ui.title.gamerules.do_fire_tick",
    ),
    i(
        "randomTickSpeed",
        GameruleGroup::World,
        3,
        0,
        4096,
        "ui.title.gamerules.random_tick_speed",
    ),
    i(
        "maxEntityCramming",
        GameruleGroup::World,
        24,
        0,
        256,
        "ui.title.gamerules.max_entity_cramming",
    ),
    b(
        "doPatrolSpawning",
        GameruleGroup::World,
        true,
        "ui.title.gamerules.do_patrol_spawning",
    ),
    b(
        "doTraderSpawning",
        GameruleGroup::World,
        true,
        "ui.title.gamerules.do_trader_spawning",
    ),
    b(
        "lavaSourceConversion",
        GameruleGroup::World,
        false,
        "ui.title.gamerules.lava_source_conversion",
    ),
    b(
        "waterSourceConversion",
        GameruleGroup::World,
        true,
        "ui.title.gamerules.water_source_conversion",
    ),
    b(
        "tntExplodes",
        GameruleGroup::World,
        true,
        "ui.title.gamerules.tnt_explodes",
    ),
    b(
        "spectatorsGenerateChunks",
        GameruleGroup::World,
        true,
        "ui.title.gamerules.spectators_generate_chunks",
    ),
    b(
        "doTileDrops",
        GameruleGroup::Drops,
        true,
        "ui.title.gamerules.do_tile_drops",
    ),
    b(
        "doMobLoot",
        GameruleGroup::Drops,
        true,
        "ui.title.gamerules.do_mob_loot",
    ),
    b("pvp", GameruleGroup::Damage, true, "ui.title.gamerules.pvp"),
    b(
        "fallDamage",
        GameruleGroup::Damage,
        true,
        "ui.title.gamerules.fall_damage",
    ),
    b(
        "fireDamage",
        GameruleGroup::Damage,
        true,
        "ui.title.gamerules.fire_damage",
    ),
    b(
        "drowningDamage",
        GameruleGroup::Damage,
        true,
        "ui.title.gamerules.drowning_damage",
    ),
    b(
        "freezeDamage",
        GameruleGroup::Damage,
        true,
        "ui.title.gamerules.freeze_damage",
    ),
    b(
        "showDeathMessages",
        GameruleGroup::Interface,
        true,
        "ui.title.gamerules.show_death_messages",
    ),
    b(
        "commandBlockOutput",
        GameruleGroup::Interface,
        true,
        "ui.title.gamerules.command_block_output",
    ),
    b(
        "reducedDebugInfo",
        GameruleGroup::Interface,
        false,
        "ui.title.gamerules.reduced_debug_info",
    ),
    b(
        "locatorBar",
        GameruleGroup::Interface,
        true,
        "ui.title.gamerules.locator_bar",
    ),
];
