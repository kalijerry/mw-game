//! 任务书里 `signal` 条件能用的计数名。

const SIGNALS: &[&str] = &[
    "vault:order_done",
    "park:high_steam",
    "park:steam",
    "park:hot_water",
    "park:gas",
    "park:air",
    "park:holder_half",
    "park:vented",
    "park:priority",
    "park:coal_64",
    "park:coal_512",
    "contract:signed",
    "contract:sample",
    "contract:batch",
    "contract:swap",
    "contract:crates",
    "contract:done:spares_steam",
    "contract:done:rail_boiler",
    "contract:done:spares_electric",
    "contract:done:substation",
    "contract:done:spares_info",
    "contract:done:server_hall",
    "contract:done:smart_line",
    "contract:phase:mine_rail:1",
    "contract:phase:mine_rail:2",
    "contract:phase:mine_rail:3",
    "contract:done:mine_rail",
    "contract:phase:harbor:1",
    "contract:phase:harbor:2",
    "contract:phase:harbor:3",
    "contract:done:harbor",
    "contract:phase:remote_station:1",
    "contract:phase:remote_station:2",
    "contract:phase:remote_station:3",
    "contract:done:remote_station",
    "contract:phase:sea_bridge:1",
    "contract:phase:sea_bridge:2",
    "contract:phase:sea_bridge:3",
    "contract:done:sea_bridge",
    "contract:phase:offshore_platform:1",
    "contract:phase:offshore_platform:2",
    "contract:phase:offshore_platform:3",
    "contract:phase:offshore_platform:4",
    "contract:phase:offshore_platform:5",
    "contract:done:offshore_platform",
    "contract:phase:maglev_trunk:1",
    "contract:phase:maglev_trunk:2",
    "contract:phase:maglev_trunk:3",
    "contract:phase:maglev_trunk:4",
    "contract:phase:maglev_trunk:5",
    "contract:done:maglev_trunk",
    "contract:phase:sky_array:1",
    "contract:phase:sky_array:2",
    "contract:phase:sky_array:3",
    "contract:phase:sky_array:4",
    "contract:phase:sky_array:5",
    "contract:done:sky_array",
    "contract:phase:era_electric:1",
    "contract:phase:era_electric:2",
    "contract:phase:era_electric:3",
    "contract:done:era_electric",
    "contract:phase:era_info:1",
    "contract:phase:era_info:2",
    "contract:phase:era_info:3",
    "contract:done:era_info",
    "contract:phase:era_smart:1",
    "contract:phase:era_smart:2",
    "contract:phase:era_smart:3",
    "contract:phase:era_smart:4",
    "contract:done:era_smart",
    "contract:done:era_plan_info_print",
    "contract:done:era_plan_smart_print",
    "contract:done:era_plan_beyond_print",
    "gate:segment_checked",
    "gate:trial",
    "gate:segment_hoisted",
    "gate:calibrated",
    "gate:ignited",
    "gate:voyage",
    "works:order_done",
    "works:bottleneck",
    "supply:landed",
    "hot_line:shot",
    "hot_line:thick",
    "hot_line:long",
    "hot_line:split",
    "hot_line:latched",
    "hot_line:fixed",
    "quantum:ratio",
    "quantum:route",
    "quantum:schedule",
    "quantum:topic",
    "quantum:special",
    "quantum:calibrated",
    "quantum:whole",
    "dense:slow",
    "dense:fast",
    "dense:ordinary",
    "dense:unrelieved",
    "dense:cracked",
    "dense:storage",
    "dense:bearing",
    "dense:thermal",
    "dense:clean",
    "dense:repressed",
    "dense:realigned",
    "magic:rite_grow",
    "magic:rite_calm",
    "magic:rite_refill",
    "magic:rite_tempo",
    "magic:rite_harvest",
    "magic:rite_wet",
    "magic:rite_echo",
    "village:traded",
    "village:settled",
    "voyage:cargo_landed",
    "voyage:ice_supplied",
    "combat:elite_killed",
    "combat:hound_tamed",
    "route:module",
    "vehicle:travel_land",
    "vehicle:travel_water",
    "vehicle:travel_air",
    "vehicle:hauled",
    "haul:delivered/transformer",
    "haul:delivered/section",
    "haul:water",
    "haul:road",
    "haul:tandem",
    "haul:split",
    "rail:hauled",
    "rail:on_time",
    "rail:fast",
    "rail:streak",
    "rail:full",
    "rail:mixed",
    "rail:heavy",
    "rail:meet",
    "rail:busy",
    "rail:express",
    "rail:trip/steam",
    "rail:trip/diesel",
    "rail:trip/electric",
    "farm:breed",
    "farm:synth",
    "farm:seed_bank",
    "farm:gh_module",
    "kitchen:ware/cookware_icebox",
    "kitchen:ware/cookware_steamer",
    "farm:shift_temp",
    "farm:shift_humid",
    "farm:fertilize",
    "farm:water",
    "husbandry:bred",
    "husbandry:collect",
    "logistics:cover",
    "logistics:cover/push",
    "logistics:cover/meter",
    "logistics:cover/pump",
    "logistics:cover/signal",
    "logistics:cover/switch",
    "logistics:cover/readout",
    "bee:specimen_take",
    "bee:specimen_put",
];

/// 宿主会上报、但只在固定地图里触发得了的计数。默认任务给普通世界用，写了就永远完不成。
/// 地图作者的自定义层不受这里限制。
const MAP_ONLY: &[&str] = &["expedition:order_done"];

/// 按模块分开记的插件：`route:module/<模块名>`。
const ROUTE_MODULES: [&str; 10] = [
    "receive",
    "supply",
    "maintain",
    "desk",
    "extract",
    "extract_t0",
    "extract_t1",
    "extract_t2",
    "sweep",
    "terminus",
];

fn module_signal(key: &str) -> bool {
    key.strip_prefix("route:module/")
        .is_some_and(|name| ROUTE_MODULES.contains(&name))
}

/// 按货分开记的铁路运量：`rail:hauled/<物品或流体键>`；键是否存在由任务测试另查。
fn rail_signal(key: &str) -> bool {
    key.strip_prefix("rail:hauled/")
        .is_some_and(|name| !name.is_empty())
}

/// 按货单分开记的村庄成交：`village:traded/<货单标识>`，标识须在货单表里。
fn trade_signal(key: &str) -> bool {
    let book = mw_village::OfferBook::from_json(mw_village::OFFERS_JSON).expect("货单表");
    key.strip_prefix("village:traded/")
        .is_some_and(|id| book.get(id).is_some())
}

/// 会跟踪成形的多方块蓝图：`structure:formed/<编号>`。
const STRUCTURES: &str = "kiln smelter large_incinerator steam_turbine fission_core \
    enriched_reactor fusion_ring plasma_turbine pool_core grand_turbine fuel_basin dry_store \
    brick_boiler fuel_cell storage_array vault_tower resolver_t3 resolver_t4 resolver_t5 \
    resolver_t6 resolver_t7 catalyst_forge_small";

/// `<厂名>` 或 `<厂名>/<货>`，货须是这座厂某道工序的产物。
fn plant_output(rest: &str) -> bool {
    match rest.split_once('/') {
        Some((name, key)) => mw_factory_host::plant_makes(name, key),
        None => mw_factory_host::plant_names().any(|p| p == rest),
    }
}

/// 整厂出货按厂名记，多方块成形按蓝图记。
fn built_signal(key: &str) -> bool {
    let plant = key.strip_prefix("plant:output/");
    let formed = key.strip_prefix("structure:formed/");
    plant.is_some_and(plant_output)
        || formed.is_some_and(|id| STRUCTURES.split_whitespace().any(|s| s == id))
}

/// 往工具胚、护甲胚里装部件：`gear:install/<类别或部件名>`。
const GEAR_PARTS: [&str; 11] = [
    "mattock_blade",
    "cleaver_blade",
    "plate",
    "lining",
    "fastener",
    "mod",
    "lining_wire_mesh",
    "armor_mod_step",
    "armor_mod_fireproof",
    "armor_mod_featherfall",
    "armor_mod_breath",
];

fn gear_signal(key: &str) -> bool {
    key.strip_prefix("gear:install/")
        .is_some_and(|name| GEAR_PARTS.contains(&name))
}

/// `key` 是宿主会上报、默认任务可以用的计数。
pub(super) fn reported(key: &str) -> bool {
    SIGNALS.contains(&key)
        || trade_signal(key)
        || rail_signal(key)
        || module_signal(key)
        || built_signal(key)
        || gear_signal(key)
}

/// 同 [`reported`]，另认按货物分的铁路运量：货得是游戏里有的物品或流体。
pub(super) fn known(key: &str, goods: [&std::collections::BTreeSet<String>; 2]) -> bool {
    let hauled = key.strip_prefix("rail:hauled/");
    hauled.map_or_else(|| reported(key), |g| goods.iter().any(|s| s.contains(g)))
}

/// 只在固定地图里触发得了的计数不在默认可用名单里。
pub(super) fn map_only_stays_out() -> bool {
    MAP_ONLY.iter().all(|k| !reported(k))
}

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
