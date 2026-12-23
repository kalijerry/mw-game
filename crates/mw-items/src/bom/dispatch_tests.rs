//! 多工艺 BOM 子树切分单元测试。

use std::collections::{BTreeMap, BTreeSet};

use super::dispatch::{deduct_live_stock, partition_bom, DispatchBadge, ManualReason};
use super::{solve_targets, BomOptions, BomTarget, IngredientPool, ProcessKind, StockSource};
use crate::bookmark::PreferredRecipe;
use crate::flow::FlowBook;
use crate::item::{ItemRegistry, ItemStack};
use crate::recipe::{Kind, Recipe, RecipeRegistry};

fn hybrid_world() -> (ItemRegistry, RecipeRegistry, FlowBook) {
    let json = r#"{"items":[
        {"key":"iron_ore","name":"Iron Ore","category":"material"},
        {"key":"iron_ingot","name":"Iron Ingot","category":"material"},
        {"key":"iron_plate","name":"Iron Plate","category":"material"},
        {"key":"log","name":"Log","category":"material"},
        {"key":"plank","name":"Plank","category":"material"},
        {"key":"chassis","name":"Chassis","category":"device"},
        {"key":"coil","name":"Coil","category":"material"}
    ]}"#;
    let reg = ItemRegistry::from_json(json).unwrap();
    let id = |k: &str| reg.id(k).unwrap();
    let mut recipes = RecipeRegistry::default();
    // 熔炉烧锭：iron_ore -> iron_ingot
    recipes
        .add(Recipe {
            id: "smelt_iron".into(),
            station: "smelter".into(),
            kind: Kind::Process {
                inputs: vec![ItemStack::new(id("iron_ore"), 1)],
                time_ms: 1000,
                energy: 10,
            },
            output: ItemStack::new(id("iron_ingot"), 1),
        })
        .unwrap();
    // 压板设备产板：iron_ingot -> iron_plate
    recipes
        .add(Recipe {
            id: "press_plate".into(),
            station: "stamping".into(),
            kind: Kind::Process {
                inputs: vec![ItemStack::new(id("iron_ingot"), 1)],
                time_ms: 800,
                energy: 20,
            },
            output: ItemStack::new(id("iron_plate"), 1),
        })
        .unwrap();
    // 绕线设备产线圈（未登记蓝图用）：iron_ingot -> coil
    recipes
        .add(Recipe {
            id: "wind_coil".into(),
            station: "winder".into(),
            kind: Kind::Process {
                inputs: vec![ItemStack::new(id("iron_ingot"), 2)],
                time_ms: 1200,
                energy: 30,
            },
            output: ItemStack::new(id("coil"), 1),
        })
        .unwrap();
    // 手工劈板：log -> 2 plank
    recipes
        .add(Recipe {
            id: "hand_plank".into(),
            station: "hand".into(),
            kind: Kind::Shapeless(vec![id("log")]),
            output: ItemStack::new(id("plank"), 2),
        })
        .unwrap();
    // 工作台手搓机壳：2 plank + 4 iron_plate + 2 iron_ingot -> 1 chassis
    recipes
        .add(Recipe {
            id: "craft_chassis".into(),
            station: "workbench".into(),
            kind: Kind::Shapeless(vec![
                id("plank"),
                id("plank"),
                id("iron_plate"),
                id("iron_plate"),
                id("iron_plate"),
                id("iron_plate"),
                id("iron_ingot"),
                id("iron_ingot"),
            ]),
            output: ItemStack::new(id("chassis"), 1),
        })
        .unwrap();

    let book = FlowBook::new(&reg, &recipes, &[]);
    (reg, recipes, book)
}

#[test]
fn hybrid_tree_splits_local_table_and_pattern_orders_without_double_ordering() {
    let (reg, _, book) = hybrid_world();
    let mut pool = IngredientPool::new();
    pool.add_item(StockSource::VaultStock, "iron_ore", 20);
    pool.add_item(StockSource::VaultStock, "iron_plate", 1);
    pool.add_item(StockSource::PlayerMain, "log", 4);

    let targets = [BomTarget::new("chassis", 1)];
    let bom = solve_targets(
        &book,
        &reg,
        &targets,
        &PreferredRecipe::new(),
        &pool,
        BomOptions::default(),
    );

    let patterns: BTreeSet<String> = ["iron_plate".into(), "iron_ingot".into()].into();
    let live: BTreeMap<String, u64> = [("iron_plate".into(), 1)].into();
    let plan = partition_bom(&bom, Some(&book), &patterns, &live);

    // 本地工作台步骤按拓扑序：先 hand_plank，后 craft_chassis。
    let local: Vec<(&str, u32)> = plan
        .local_table_steps
        .iter()
        .map(|s| (s.recipe_id.as_str(), s.runs))
        .collect();
    assert_eq!(local, vec![("hand_plank", 1), ("craft_chassis", 1)]);

    // 压板设备已扣减已有 1 块库存，仅需 3 块；机壳另直接需 2 根锭（压板内部 3 根不重复下单）。
    let orders: BTreeMap<&str, u64> = plan
        .order_targets
        .iter()
        .map(|o| (o.item_key.as_str(), o.qty))
        .collect();
    assert_eq!(orders.get("iron_plate"), Some(&3));
    assert_eq!(orders.get("iron_ingot"), Some(&2));
    assert_eq!(orders.len(), 2);

    assert!(plan.manual_or_missing.is_empty());
    assert_eq!(plan.badge_for("chassis"), Some(DispatchBadge::LocalTable));
    assert_eq!(
        plan.badge_for("iron_plate"),
        Some(DispatchBadge::PatternOrder)
    );
}

#[test]
fn pure_chained_pattern_subtree_only_orders_root_and_respects_live_stock() {
    let (reg, _, book) = hybrid_world();
    let mut pool = IngredientPool::new();
    pool.add_item(StockSource::VaultStock, "iron_ore", 20);
    pool.add_item(StockSource::VaultStock, "iron_ingot", 2);

    let targets = [BomTarget::new("iron_plate", 4)];
    let bom = solve_targets(
        &book,
        &reg,
        &targets,
        &PreferredRecipe::new(),
        &pool,
        BomOptions::default(),
    );
    let patterns: BTreeSet<String> = ["iron_plate".into(), "iron_ingot".into()].into();
    let live: BTreeMap<String, u64> = [("iron_plate".into(), 1), ("iron_ingot".into(), 2)].into();
    let plan = partition_bom(&bom, Some(&book), &patterns, &live);

    // 已有 1 块铁板时只下单 3 块，且不重复对子级 iron_ingot 下单。
    assert_eq!(plan.target_pairs(), vec![("iron_plate".into(), 3)]);
    assert!(plan.local_table_steps.is_empty());

    // 二次实时扣减：若此时库存涨到 3 块，幂等归零不重复下单。
    let live_after: BTreeMap<String, u64> = [("iron_plate".into(), 3)].into();
    assert!(deduct_live_stock(&plan.target_pairs(), &live_after).is_empty());
}

#[test]
fn unregistered_process_step_reports_missing_pattern() {
    let (reg, _, book) = hybrid_world();
    let mut pool = IngredientPool::new();
    pool.add_item(StockSource::VaultStock, "iron_ore", 10);

    let targets = [BomTarget::new("coil", 1)];
    let bom = solve_targets(
        &book,
        &reg,
        &targets,
        &PreferredRecipe::new(),
        &pool,
        BomOptions::default(),
    );
    // 仅登记铁锭蓝图，未登记线圈蓝图。
    let patterns: BTreeSet<String> = ["iron_ingot".into()].into();
    let plan = partition_bom(&bom, Some(&book), &patterns, &BTreeMap::new());

    assert_eq!(plan.target_pairs(), vec![("iron_ingot".into(), 2)]);
    assert_eq!(plan.manual_or_missing.len(), 1);
    assert_eq!(plan.manual_or_missing[0].item_key, "coil");
    assert_eq!(
        plan.manual_or_missing[0].reason,
        ManualReason::MissingPattern
    );
    assert_eq!(plan.manual_or_missing[0].process_kind, ProcessKind::Machine);
}
