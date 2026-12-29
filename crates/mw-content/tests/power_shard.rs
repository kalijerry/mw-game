//! 电力分片燃料发电机与变压器：缺失的分片方块被跳过而不是报错，数值表含燃料发电机与一至七级变压器。
use mw_content::{default_items, Content, POWER_SHARD_JSON};
use mw_world::Registry;

#[test]
fn table_holds_fuel_generators_and_transformers() {
    let d: serde_json::Value = serde_json::from_str(POWER_SHARD_JSON).unwrap();
    let keys: Vec<_> = d.as_object().unwrap().keys().collect();
    assert_eq!(
        keys,
        [
            "bus",
            "cables",
            "converters",
            "diodes",
            "drought",
            "earth_races",
            "fluid_generators",
            "fluid_recipes",
            "gearboxes",
            "generators",
            "heat_sources",
            "hot_machines",
            "lined_races",
            "liquids",
            "machines",
            "motors",
            "reservoirs",
            "shafts",
            "storages",
            "transformers"
        ]
    );
    // 能量口：一至七级、宽 1、2、4 共 21 个，上限为该级额定功率 10×3^级 乘宽度。
    // 另有线缆支架、分线盒、线路开关、分区开关与电网计量表五件输电部件，不算口。
    let all = d["cables"].as_array().unwrap();
    // 两种超导电缆另算。
    assert_eq!(all.len(), 21 + 5 + 1 + 2);
    let ports: Vec<_> = all
        .iter()
        .filter(|c| c["block"].as_str().unwrap().contains("energy_port"))
        .collect();
    assert_eq!(ports.len(), 22); // 另有熔星炉七档能量口
    let p = ports
        .iter()
        .find(|c| c["block"] == "base:energy_port_t3_w2")
        .unwrap();
    assert_eq!(
        (p["tier"].as_u64(), p["capacity"].as_u64()),
        (Some(3), Some(540))
    );
    let trs = d["transformers"].as_array().unwrap();
    assert_eq!(trs.len(), 7);
    for (i, t) in trs.iter().enumerate() {
        assert_eq!(t["block"], format!("base:transformer_t{}", i + 1));
        assert_eq!(t["high_tier"], i + 1);
    }
    let blocks: Vec<_> = d["generators"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| g["block"].as_str().unwrap())
        .collect();
    // 三档燃烧室是单方块近似的燃料发电机（输出上限取分片的每口 270），让玩家有三档电源。
    assert_eq!(
        blocks,
        [
            "base:generator_t2",
            "base:combustion_chamber_controller_t3",
            "base:incinerator_t1",
            "base:waterwheel_t0",
            "base:waterwheel_t1",
            "base:animal_capstan",
            "base:overshot_wheel",
            "base:wind_hub",
            "base:generator_rare_earth_t3",
            "base:wind_turbine_wood",
            "base:wind_turbine_metal",
            "base:wind_turbine_composite",
            "base:geothermal_well_t1",
            "base:tidal_turbine_t2",
            "base:heat_recovery_t2",
            "base:hrsg_double_t3",
            "base:hrsg_triple_t4",
            "base:hand_crank_t0",
            "base:creative_source",
            "base:omni_instrument"
        ]
    );
}

#[test]
fn a_world_without_shard_blocks_loads_nothing_and_does_not_fail() {
    let (items, recipes) = default_items().unwrap();
    Content::load_power_shard(&items, &recipes, &Registry::new()).unwrap();
}

#[test]
fn the_table_lists_the_fluid_burning_generators() {
    let power: serde_json::Value = serde_json::from_str(POWER_SHARD_JSON).unwrap();
    let gens = power["fluid_generators"].as_array().unwrap();
    let blocks: Vec<_> = gens.iter().map(|g| g["block"].as_str().unwrap()).collect();
    assert_eq!(
        blocks,
        [
            "base:back_pressure_turbine",
            "base:gas_generator_t1",
            "base:gas_generator_t2",
            "base:steam_engine_t0",
            "base:steam_engine_t1",
            "base:steam_engine_t2",
            "base:enriched_reactor_controller_t4",
            "base:plasma_turbine_controller_t5",
            "base:fuel_cell_controller_t3",
            "base:hot_medium_generator"
        ]
    );
}

#[test]
fn bus_blocks_register_when_the_world_has_them() {
    use mw_machine::{Factory, Plant};
    use mw_power::{FlowAllocator, Grid, GridSpec};
    use mw_world::{BlockDef, BlockRegistry};
    let names = [
        "base:busbar_t4",
        "base:busbar_relay_t6",
        "base:busbar_terminal_t3",
        "base:remote_station",
    ];
    let mut reg = Registry::new();
    for (i, n) in names.iter().enumerate() {
        reg.register(BlockDef::solid(n, i as u32 + 1)).unwrap();
    }
    let (items, recipes) = default_items().unwrap();
    let content = Content::load_power_shard(&items, &recipes, &reg).unwrap();
    let mut factory = Factory::new(Plant::new(
        Grid::new(GridSpec::default()),
        Box::new(FlowAllocator),
    ));
    content.install(&mut factory);
    for n in names {
        assert!(factory.cables.is_bus(reg.lookup(n).unwrap()), "{n}");
    }
}

#[test]
fn geartrain_blocks_register_when_the_world_has_them() {
    use mw_machine::{Factory, Plant};
    use mw_power::{FlowAllocator, Grid, GridSpec};
    use mw_world::BlockRegistry;
    let mut reg = Registry::new();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    let (items, recipes) = default_items().unwrap();
    let content = Content::load_power_shard(&items, &recipes, &reg).unwrap();
    let mut factory = Factory::new(Plant::new(
        Grid::new(GridSpec::default()),
        Box::new(FlowAllocator),
    ));
    content.install(&mut factory);
    let mut count = 0;
    for stem in ["gear_shaft", "gear_small", "gear_large"] {
        for suffix in ["", ":x", ":z"] {
            let name = format!("base:{stem}{suffix}");
            assert!(
                factory.cables.is_drive_part(reg.lookup(&name).unwrap()),
                "{name}"
            );
            count += 1;
        }
    }
    for name in [
        "base:gear_corner",
        "base:gear_corner_nx_ny",
        "base:gear_corner_nx_py",
        "base:gear_corner_nx_nz",
        "base:gear_corner_nx_pz",
        "base:gear_corner_px_ny",
        "base:gear_corner_px_nz",
        "base:gear_corner_px_pz",
        "base:gear_corner_ny_nz",
        "base:gear_corner_ny_pz",
        "base:gear_corner_py_nz",
        "base:gear_corner_py_pz",
    ] {
        assert!(
            factory.cables.is_drive_part(reg.lookup(name).unwrap()),
            "{name}"
        );
        count += 1;
    }
    assert_eq!(count, 21);
}

#[test]
fn steam_boilers_close_the_loop_with_steam_engines_and_all_logs() {
    let d: serde_json::Value = serde_json::from_str(POWER_SHARD_JSON).unwrap();
    let recipes = d["fluid_recipes"].as_array().unwrap();
    let produces_steam = |station: &str, item: Option<&str>, fluid: &str| {
        recipes.iter().any(|r| {
            r["station"].as_str() == Some(station)
                && r["inputs"]
                    .as_array()
                    .is_some_and(|i| i.iter().any(|p| p[0].as_str() == Some(fluid)))
                && r["outputs"]
                    .as_array()
                    .is_some_and(|o| o.iter().any(|p| p[0].as_str() == Some("steam")))
                && item.is_none_or(|k| {
                    r["items"]
                        .as_array()
                        .is_some_and(|it| it.iter().any(|p| p[0].as_str() == Some(k)))
                })
        })
    };
    for fuel in [
        "coal",
        "charcoal",
        "log",
        "log_birch",
        "log_pine",
        "log_redwood",
        "log_steam",
    ] {
        assert!(
            produces_steam("boiler_small", Some(fuel), "water"),
            "boiler_small 缺少 {fuel} 烧汽配方"
        );
    }
    assert!(
        produces_steam("boiler_liquid", None, "fuel_oil"),
        "boiler_liquid 缺少 fuel_oil 烧汽配方"
    );
    let gens = d["fluid_generators"].as_array().unwrap();
    for block in [
        "base:steam_engine_t0",
        "base:steam_engine_t1",
        "base:steam_engine_t2",
    ] {
        let g = gens
            .iter()
            .find(|g| g["block"].as_str() == Some(block))
            .unwrap_or_else(|| panic!("缺少蒸汽发电机 {block}"));
        assert!(
            g["fuels"]["steam"].as_u64().is_some_and(|v| v > 0),
            "{block} 须消费 steam"
        );
    }
}

/// 带动传动轴的动力源最高二档：更高档的机器靠轴开不了工，绕不过电缆。
#[test]
fn no_shaft_source_reaches_past_tier_two() {
    let power: serde_json::Value = serde_json::from_str(POWER_SHARD_JSON).unwrap();
    let gens = power["fluid_generators"].as_array().unwrap();
    for g in gens.iter().filter(|g| g["shaft"] == true) {
        let block = g["block"].as_str().unwrap();
        let tier = block
            .rsplit_once("_t")
            .and_then(|(_, t)| t.parse::<u8>().ok());
        assert!(
            tier.is_some_and(|t| t <= 2),
            "{block} 能带轴又超过二档，要重查电缆入口"
        );
    }
}
