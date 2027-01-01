//! `catalog`、`content`、`content_bus`、`content_cooler`、`chem_reactor_items` 与
//! `composite_items` 的接线集成测试：覆盖登记与唯一性校验、跨模块一致性、确定性
//! 以及非法数据与重复登记拒收。

use mw_content::catalog::{self, CatalogError, CatalogFile, Entry, Kind, Phase, MAX_BATCH};
use mw_content::shard_blocks::register_shell_blocks;
use mw_content::shard_items::cooler_balance;
use mw_content::whole_machines::{goods_keys, machine_keys};
use mw_content::{
    chem_fluid_id, chem_reactor_temperatures, default_items, plant_items_with, Content,
};
use mw_machine::{Factory, Plant};
use mw_power::{GreedyAllocator, Grid, GridSpec, MAX_TIER};
use mw_world::{BlockDef, BlockRegistry, Registry};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

fn def_with_bus(bus: Value) -> String {
    json!({"cables": [], "generators": [], "storages": [], "machines": [], "fluid_recipes": [], "bus": bus}).to_string()
}

fn minimal_blocks(names: &[&str]) -> Registry {
    let mut reg = Registry::new();
    for (i, name) in names.iter().enumerate() {
        reg.register(BlockDef::solid(name, i as u32 + 1)).unwrap();
    }
    reg
}

fn entry(id: &str, phase: Phase, owner: Option<&str>) -> Entry {
    Entry {
        file: "s.md".into(),
        section: "1".into(),
        listed_as: id.into(),
        ids: vec![id.into()],
        name: "示例".into(),
        kind: Kind::Item,
        class: None,
        tier: None,
        role: "测试".into(),
        origin: "合成".into(),
        phase,
        existing: vec![],
        owner: owner.map(str::to_owned),
        alias_of: None,
        skip_reason: (phase == Phase::Skip).then(|| "暂缓".into()),
        design_pending: false,
        merged_from: vec![],
        attrs: BTreeMap::new(),
    }
}

fn file(catalog: &str, entries: Vec<Entry>) -> CatalogFile {
    CatalogFile {
        catalog: catalog.into(),
        batch: 1,
        sources: vec!["s.md".into()],
        entries,
    }
}

#[test]
fn catalog_parse_expand_and_check_enforce_batch_uniqueness_and_refs() {
    let over: Vec<_> = (0..=MAX_BATCH)
        .map(|n| entry(&format!("base:i_{n}"), Phase::First, None))
        .collect();
    let over_json = serde_json::to_string(&file("industry", over)).unwrap();
    assert!(matches!(
        catalog::parse(&over_json),
        Err(CatalogError::TooMany { n, .. }) if n == MAX_BATCH + 1
    ));

    let expanded = catalog::expand("base:busbar_t{4,6}").unwrap();
    assert_eq!(expanded, vec!["base:busbar_t4", "base:busbar_t6"]);
    assert_eq!(catalog::expand("base:busbar_t{4,6}"), Some(expanded));
    assert!(catalog::expand("base:bad__id").is_none());

    let mut dup_a = entry("base:shared", Phase::First, None);
    dup_a.existing = vec!["base:shared".into()];
    let mut dup_b = dup_a.clone();
    dup_b.existing = vec!["base:shared".into()];
    let errs = catalog::check(
        &[file("industry", vec![dup_a]), file("power", vec![dup_b])],
        &|id| id == "base:shared",
    );
    assert!(errs
        .iter()
        .any(|e| matches!(e, CatalogError::Duplicate { id, .. } if id == "base:shared")));

    let mut bad_skip = entry("base:skip_x", Phase::Skip, None);
    bad_skip.skip_reason = Some("  ".into());
    let mut bad_reason = entry("base:rsn_x", Phase::First, None);
    bad_reason.skip_reason = Some("不应填写".into());
    let mut bad_alias = entry("base:als_x", Phase::First, None);
    bad_alias.alias_of = Some("base:missing".into());
    let bad_owner = entry("base:ref_x", Phase::First, Some("power"));
    let mut mismatch = entry("base:ex_x", Phase::First, None);
    mismatch.existing = vec!["base:ex_x".into()];
    let errs = catalog::check(
        &[
            file(
                "industry",
                vec![bad_skip, bad_reason, bad_alias, bad_owner, mismatch],
            ),
            file("power", vec![]),
        ],
        &|_| false,
    );
    assert!(errs
        .iter()
        .any(|e| matches!(e, CatalogError::SkipWithoutReason { id } if id == "base:skip_x")));
    assert!(errs
        .iter()
        .any(|e| matches!(e, CatalogError::ReasonWithoutSkip { id } if id == "base:rsn_x")));
    assert!(errs.iter().any(|e| matches!(e, CatalogError::DanglingRef { id, target } if id == "base:als_x" && target == "base:missing")));
    assert!(errs.iter().any(|e| matches!(e, CatalogError::DanglingRef { id, target } if id == "base:ref_x" && target == "power")));
    assert!(errs.iter().any(
        |e| matches!(e, CatalogError::ExistingMismatch { id, expected: false } if id == "base:ex_x")
    ));

    let mut owned = entry("base:owned", Phase::First, None);
    owned
        .attrs
        .insert("owner:base:owned".into(), "power".into());
    let ok = [
        file("industry", vec![owned]),
        file("power", vec![entry("base:owned", Phase::First, None)]),
    ];
    assert!(catalog::check(&ok, &|_| false).is_empty());
}

#[test]
fn content_bus_accepts_valid_kinds_and_rejects_invalid_defs() {
    let (items, recipes) = default_items().unwrap();
    let reg = minimal_blocks(&[
        "base:b_line",
        "base:b_relay",
        "base:b_term",
        "base:b_direct",
        "base:b_station",
        "base:b_remote",
    ]);
    let valid = def_with_bus(json!([
        {"block": "base:b_line", "kind": "line", "capacity": 1000},
        {"block": "base:b_relay", "kind": "relay", "capacity": 2000},
        {"block": "base:b_term", "kind": "terminal", "tier": MAX_TIER},
        {"block": "base:b_direct", "kind": "direct", "capacity": 3000},
        {"block": "base:b_station", "kind": "station", "tier": 1},
        {"block": "base:b_remote", "kind": "remote"}
    ]));
    let content = Content::from_json(&valid, &items, &recipes, &reg).unwrap();
    let mut factory = Factory::new(Plant::new(
        Grid::new(GridSpec::default()),
        Box::new(GreedyAllocator),
    ));
    content.install(&mut factory);

    let bad = [
        json!([{"block": "base:b_line", "kind": "line", "capacity": 0}]),
        json!([{"block": "base:b_relay", "kind": "relay", "capacity": 0}]),
        json!([{"block": "base:b_direct", "kind": "direct", "capacity": 0}]),
        json!([{"block": "base:b_term", "kind": "terminal", "tier": 0}]),
        json!([{"block": "base:b_term", "kind": "terminal", "tier": MAX_TIER + 1}]),
        json!([{"block": "base:b_station", "kind": "station", "tier": 0}]),
        json!([{"block": "base:b_line", "kind": "bogus", "capacity": 10}]),
        json!([{"block": "base:missing_bus", "kind": "remote"}]),
    ];
    for case in bad {
        let raw = def_with_bus(case);
        assert!(
            Content::from_json(&raw, &items, &recipes, &reg).is_err(),
            "expected rejection for {raw}"
        );
    }
}

#[test]
fn content_fluid_lookup_take_recipes_and_cooler_wiring_are_consistent() {
    let (items, recipes) = default_items().unwrap();
    let mut reg = Registry::new();
    let mut stone = BlockDef::solid("base:stone", 1);
    stone.textures = [1, 1, 2, 3, 1, 1];
    reg.register(stone).unwrap();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    register_shell_blocks(&mut reg).unwrap();

    let mut shell_a = Content::load_shell(&items, &recipes, &reg).unwrap();
    let shell_b = Content::load_shell(&items, &recipes, &reg).unwrap();
    assert_eq!(chem_fluid_id("nonexistent_fluid"), None);
    for key in ["coolant", "warm_water"] {
        let id = chem_fluid_id(key).unwrap();
        assert_eq!(shell_a.fluid_id(key), Some(id));
        assert_eq!(shell_a.fluid_key(id), Some(key));
        assert_eq!(shell_b.fluid_id(key), Some(id));
    }
    assert_eq!(shell_a.fluid_key(0), None);

    let cooler = reg.lookup("base:cooler_t2").unwrap();
    let ids_a: Vec<_> = shell_a.recipes_for(cooler).iter().map(|r| r.id).collect();
    let ids_b: Vec<_> = shell_b.recipes_for(cooler).iter().map(|r| r.id).collect();
    assert_eq!(ids_a, ids_b);
    assert!(ids_a.iter().all(|&id| id >= cooler_balance::RECIPE_BASE));

    let taken = shell_a.take_recipes();
    let taken_ids: Vec<_> = taken.get(&cooler).unwrap().iter().map(|r| r.id).collect();
    assert_eq!(taken_ids, ids_a);
    assert!(shell_a.recipes_for(cooler).is_empty());

    let bad_charge = json!({
        "cables": [], "generators": [], "machines": [], "fluid_recipes": [],
        "storages": [{"block": "base:stone", "tier": 1, "width": 1, "capacity_units": 10, "leak": 0, "charge": "invalid", "priority": 0}]
    }).to_string();
    assert!(Content::from_json(&bad_charge, &items, &recipes, &reg).is_err());

    let bad_energy = json!({
        "cables": [], "generators": [], "storages": [],
        "machines": [{"block": "base:stone", "station": "chem_t1", "tier": 1, "slots": 1, "width": 1, "input_cap": 1, "output_cap": 1}],
        "fluid_recipes": [{"key": "bad_frac", "station": "chem_t1", "min_tier": 1, "inputs": [], "outputs": [], "time_ms": 3000, "energy": 1}]
    }).to_string();
    assert!(Content::from_json(&bad_energy, &items, &recipes, &reg).is_err());
}

#[test]
fn chem_reactor_and_composite_items_wire_cleanly_and_deterministically() {
    let temps = chem_reactor_temperatures();
    assert_eq!(temps, chem_reactor_temperatures());
    assert_eq!((temps[0].1, temps[1].1), (1500, 2500));
    assert_ne!(temps[0].0, temps[1].0);
    assert!(temps.iter().all(|(id, _)| (110_000..120_000).contains(id)));

    let machines: Vec<_> = machine_keys().collect();
    let goods: Vec<_> = goods_keys().collect();
    assert_eq!(
        machines.len(),
        machines.iter().collect::<BTreeSet<_>>().len()
    );
    assert_eq!(goods.len(), goods.iter().collect::<BTreeSet<_>>().len());
    assert_eq!(machines, machine_keys().collect::<Vec<_>>());
    assert_eq!(goods, goods_keys().collect::<Vec<_>>());

    let (items, recipes) = plant_items_with(r#"{"items":[]}"#).unwrap();
    for (coil, shell, wire) in [
        ("reaction_coil_t2", "shell_t2", "coil_copper"),
        ("reaction_coil_t4", "shell_t4", "coil_aluminum"),
        ("reaction_coil_t6", "shell_t6", "w_filament"),
    ] {
        assert!(machines.contains(&coil), "missing {coil}");
        let r = recipes
            .all()
            .iter()
            .find(|r| r.id == format!("shardm_line_{coil}"))
            .unwrap();
        assert_eq!(r.output.item, items.id(coil).unwrap());
        let ing: BTreeSet<_> = r.ingredients().iter().map(|s| s.item).collect();
        assert!(ing.contains(&items.id(shell).unwrap()));
        assert!(ing.contains(&items.id(wire).unwrap()));
    }

    for k in [
        "plant_terminal_composite",
        "comp_prepreg_t6",
        "comp_layup_uni_t6",
        "comp_layup_quasi_t6",
        "comp_vacuum_table",
        "comp_autoclave_beam_t6",
        "comp_autoclave_panel_t6",
        "comp_autoclave_mixed_t6",
        "comp_pressure_station",
        "comp_trim_beam_t6",
        "comp_trim_panel_t6",
        "comp_ndt_beam_t6",
        "comp_ndt_panel_t6",
        "comp_repair_t6",
        "comp_chopper_t6",
        "comp_wing_bond_t6",
        "comp_blade_bond_t6",
        "comp_tank_bond_t6",
    ] {
        assert!(machines.contains(&k), "missing composite machine {k}");
    }
    for g in [
        "prepreg",
        "composite_beam",
        "composite_panel",
        "chopped_fiber",
    ] {
        assert!(goods.contains(&g) && items.id(g).is_some());
    }
    for (rid, out_key, count) in [
        ("shardm_line_prepreg_filament", "prepreg", 8),
        ("shardm_line_board_short_fiber", "glass_fiber_sheet", 2),
    ] {
        let r = recipes.all().iter().find(|r| r.id == rid).unwrap();
        assert_eq!(r.output.item, items.id(out_key).unwrap());
        assert_eq!(r.output.count, count);
    }
}
