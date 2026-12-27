//! 多目标 BOM 集成验收测试：催化剂、容器返还、工具耐久（含 `mw-gear`）、未解析叶节点与字节确定性。

use std::collections::BTreeMap;

use mw_items::bom::{
    solve_group, solve_targets, solve_targets_with_rules, BomOptions, BomRules, BomTarget,
    Craftability, IngredientPool, ProcessKind, StockSource,
};
use mw_items::flow::FlowBook;
use mw_items::{
    BookmarkEntry, FluidRecipe, GroupMode, ItemRegistry, ItemStack, Kind, PreferredRecipe, Recipe,
    RecipeGroup, RecipeRegistry,
};

fn items() -> ItemRegistry {
    let json = r#"{"items":[
        {"key":"plank","name":"Plank","category":"material"},
        {"key":"stick","name":"Stick","category":"material"},
        {"key":"iron_ore","name":"Iron Ore","category":"material"},
        {"key":"iron_ingot","name":"Iron Ingot","category":"material"},
        {"key":"iron_nugget","name":"Iron Nugget","category":"material"},
        {"key":"gear","name":"Gear","category":"material"},
        {"key":"catalyst_core","name":"Catalyst Core","category":"material"},
        {"key":"water_bucket","name":"Water Bucket","category":"other"},
        {"key":"empty_bucket","name":"Empty Bucket","category":"other"},
        {"key":"hammer","name":"Hammer","category":"tool","max_stack":1,"tool":{"kind":"pickaxe","tier":1,"speed_pct":150,"max_durability":10}}
    ]}"#;
    ItemRegistry::from_json(json).unwrap()
}

fn add(
    reg: &mut RecipeRegistry,
    it: &ItemRegistry,
    id: &str,
    st: &str,
    ins: &[(&str, u32)],
    out: (&str, u32),
    cost: (u32, u32),
) {
    let inputs = ins
        .iter()
        .map(|(k, n)| ItemStack::new(it.id(k).unwrap(), *n))
        .collect();
    let kind = Kind::Process {
        inputs,
        time_ms: cost.0,
        energy: cost.1,
    };
    let output = ItemStack::new(it.id(out.0).unwrap(), out.1);
    reg.add(Recipe {
        id: id.into(),
        station: st.into(),
        kind,
        output,
    })
    .unwrap();
}

#[test]
fn catalyst_stays_one_and_tool_durability_accumulates_with_warning() {
    let it = items();
    let mut r = RecipeRegistry::default();
    add(
        &mut r,
        &it,
        "forge_gear",
        "workbench",
        &[
            ("iron_ingot", 2),
            ("catalyst_core", 1),
            ("hammer", 1),
            ("water_bucket", 1),
        ],
        ("gear", 1),
        (500, 20),
    );
    let book = FlowBook::new(&it, &r, &[]);
    let mut rules = BomRules::default();
    rules.global_catalysts.insert("catalyst_core".into());
    rules
        .container_remainders
        .insert("water_bucket".into(), "empty_bucket".into());

    let mut pool = IngredientPool::new();
    pool.add_item(StockSource::PlayerMain, "iron_ingot", 100);
    pool.add_item(StockSource::PlayerMain, "water_bucket", 100);
    pool.add_item(StockSource::PlayerMain, "catalyst_core", 1);
    let mut gear_tool = mw_gear::ToolState::new(mw_gear::ToolParts {
        shape: mw_gear::Shape::Hammer,
        blade: "iron".into(),
        handle: "wood".into(),
        binding: "rope".into(),
    });
    gear_tool.wear = 7;
    pool.add_gear_tool("hammer", &gear_tool, 10); // remaining = 3, need 5 -> shortage 2

    let t = [BomTarget::new("gear", 5)];
    let s = solve_targets_with_rules(
        &book,
        &it,
        &t,
        &PreferredRecipe::new(),
        &pool,
        BomOptions::default(),
        &rules,
    );
    assert_eq!(
        (
            s.catalysts.len(),
            s.catalysts[0].required,
            s.catalysts[0].missing
        ),
        (1, 1, false)
    );
    assert_eq!(
        (
            s.durability_costs[0].wear_needed,
            s.durability_costs[0].remaining_have,
            s.durability_costs[0].shortage,
            s.durability_costs[0].insufficient
        ),
        (5, 3, 2, true)
    );
    assert_eq!(
        (s.remainders[0].item_key.as_str(), s.remainders[0].count),
        ("empty_bucket", 5)
    );
    assert_eq!(
        (s.total_time_ms, s.total_energy, s.craftability),
        (2500, 100, Craftability::Missing)
    );
}

#[test]
fn multi_target_group_is_byte_deterministic_and_tracks_fluid_byproducts() {
    let it = items();
    let mut r = RecipeRegistry::default();
    add(
        &mut r,
        &it,
        "smelt_iron",
        "smelter",
        &[("iron_ore", 1)],
        ("iron_ingot", 1),
        (2000, 40),
    );
    add(
        &mut r,
        &it,
        "mk_gear",
        "workbench",
        &[("iron_ingot", 4)],
        ("gear", 1),
        (0, 0),
    );
    add(
        &mut r,
        &it,
        "mk_stick",
        "hand",
        &[("plank", 2)],
        ("stick", 4),
        (0, 0),
    );
    let fluid = FluidRecipe {
        station: "washer".into(),
        fluids_in: vec![("water".into(), 1000)],
        fluids_out: vec![("brine".into(), 250)],
        items_in: vec![("iron_ore".into(), 1)],
        items_out: vec![("iron_nugget".into(), 2)],
        time_ms: 800,
        energy: 15,
        ..Default::default()
    };
    let book = FlowBook::new(&it, &r, &[fluid]);
    let mut group = RecipeGroup::new("g1", "Starter", GroupMode::ChainMode);
    group.batch_multiplier = 2;
    group.entries = vec![
        BookmarkEntry::PinnedItem {
            item_key: "gear".into(),
            target_count: 1,
        },
        BookmarkEntry::SavedRecipe {
            recipe_id: "mk_stick".into(),
            output_key: "stick".into(),
            target_count: 1,
            pinned_inputs: BTreeMap::new(),
        },
        BookmarkEntry::PinnedItem {
            item_key: "iron_nugget".into(),
            target_count: 1,
        },
    ];
    let pool = IngredientPool::new();
    let first = solve_group(
        &book,
        &it,
        &group,
        &PreferredRecipe::new(),
        &pool,
        BomOptions::default(),
    );
    let bytes = serde_json::to_vec(&first).unwrap();
    for _ in 0..8 {
        let again = solve_group(
            &book,
            &it,
            &group,
            &PreferredRecipe::new(),
            &pool,
            BomOptions::default(),
        );
        assert_eq!(serde_json::to_vec(&again).unwrap(), bytes);
    }
    assert!(first
        .leftovers
        .iter()
        .any(|l| l.item_key == "fluid:brine" && l.count == 250));
    assert!(first
        .nodes
        .iter()
        .any(|n| n.process_kind == ProcessKind::Smelter));
}

#[test]
fn depth_limit_marks_unresolved_leaf_and_way_retains_recipe_id() {
    let it = items();
    let mut r = RecipeRegistry::default();
    add(
        &mut r,
        &it,
        "smelt_iron",
        "smelter",
        &[("iron_ore", 1)],
        ("iron_ingot", 1),
        (1000, 10),
    );
    add(
        &mut r,
        &it,
        "mk_gear",
        "workbench",
        &[("iron_ingot", 4)],
        ("gear", 1),
        (0, 0),
    );
    let book = FlowBook::new(&it, &r, &[]);
    let gear_res = book.id_by_key("gear").unwrap();
    assert_eq!(book.ways(gear_res)[0].recipe_id.as_deref(), Some("mk_gear"));

    let opts = BomOptions {
        reuse_held_intermediates: true,
        max_depth: 1,
    };
    let s = solve_targets(
        &book,
        &it,
        &[BomTarget::new("gear", 1)],
        &PreferredRecipe::new(),
        &IngredientPool::new(),
        opts,
    );
    assert!(s.has_unresolved);
    let ingot = s.nodes.iter().find(|n| n.item_key == "iron_ingot").unwrap();
    assert!(ingot.unresolved && ingot.depth_limited);
}
