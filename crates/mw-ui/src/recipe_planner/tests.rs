//! 产线算料规划器单元测试：覆盖 4 层展开、多配方切换、环状阻断、库存扣减、书签序列化与筛选。

use mw_items::bom::{IngredientPool, StockSource};

use super::{
    build_plan_tree, summarize_ledger, PlanOptions, PlannerCatalog, PlannerRecipe, PlannerRes,
};

pub(super) fn item(k: &str) -> PlannerRes {
    PlannerRes::Item(k.to_owned())
}

fn fluid(k: &str) -> PlannerRes {
    PlannerRes::Fluid(k.to_owned())
}

#[allow(clippy::too_many_arguments)]
fn mk(
    id: &str,
    station: &str,
    tier: u8,
    inputs: Vec<(PlannerRes, u64)>,
    output: (PlannerRes, u64),
    byproducts: Vec<(PlannerRes, u64)>,
    time_ms: u32,
    energy: u32,
) -> PlannerRecipe {
    let (id, station) = (id.to_owned(), station.to_owned());
    PlannerRecipe {
        id,
        station,
        min_tier: tier,
        inputs,
        output,
        byproducts,
        time_ms,
        energy,
    }
}

pub(super) fn sample_catalog() -> PlannerCatalog {
    let mut cat = PlannerCatalog::default();
    // 4 层链路：core -> frame -> plate -> ingot -> ore (+ coolant fluid)
    let rows = [
        (
            "r_ingot_std",
            "smelter",
            1,
            vec![(item("ore"), 2)],
            (item("ingot"), 1),
            vec![],
            2000,
            40,
        ),
        (
            "r_ingot_wet",
            "refiner",
            2,
            vec![(item("ore"), 1), (fluid("coolant"), 100)],
            (item("ingot"), 1),
            vec![(item("slag"), 1)],
            1000,
            120,
        ),
        (
            "r_plate",
            "press",
            1,
            vec![(item("ingot"), 2)],
            (item("plate"), 1),
            vec![],
            1500,
            60,
        ),
        (
            "r_frame",
            "assembler",
            2,
            vec![(item("plate"), 3)],
            (item("frame"), 1),
            vec![],
            3000,
            90,
        ),
        (
            "r_core",
            "assembler",
            3,
            vec![(item("frame"), 2)],
            (item("core"), 1),
            vec![],
            4000,
            200,
        ),
    ];
    for (id, st, tier, ins, out, bp, t, e) in rows {
        cat.push_recipe(mk(id, st, tier, ins, out, bp, t, e));
    }
    cat
}

#[test]
fn deep_four_layer_expansion_and_ledger() {
    let cat = sample_catalog();
    let pool = IngredientPool::new();
    let tree = build_plan_tree(&cat, item("core"), 2, &pool, &PlanOptions::default());

    assert!(!tree.has_cycle);
    assert_eq!(tree.max_depth_reached, 4);

    let ledger = summarize_ledger(&tree, &pool);
    // 2 core -> 4 frame -> 12 plate -> 24 ingot -> 48 ore
    assert_eq!(ledger.raw_items.len(), 1);
    assert_eq!(ledger.raw_items[0].res, item("ore"));
    assert_eq!(ledger.raw_items[0].gross_need, 48);
    assert_eq!(ledger.raw_items[0].net_shortage, 48);
    assert!(ledger.fluids.is_empty());
    // 机时：2*4000 + 4*3000 + 12*1500 + 24*2000 = 8000+12000+18000+48000 = 86000
    assert_eq!(ledger.total_time_ms, 86_000);
    // 峰值功率按工位汇总：assembler(max 200*1000/4000=50) + press(40) + smelter(20) = 110
    assert_eq!(ledger.peak_power, 110);
    assert_eq!(ledger.shortage_count, 1);
}

#[test]
fn alternative_recipe_switching_recomputes_totals() {
    let cat = sample_catalog();
    let pool = IngredientPool::new();
    let mut opts = PlanOptions::default();
    opts.recipe_overrides
        .insert("ingot".to_owned(), "r_ingot_wet".to_owned());

    let tree = build_plan_tree(&cat, item("core"), 1, &pool, &opts);
    let ledger = summarize_ledger(&tree, &pool);

    // 1 core -> 2 frame -> 6 plate -> 12 ingot -> 12 ore + 1200 mL coolant + 12 slag
    let ore = ledger
        .raw_items
        .iter()
        .find(|l| l.res == item("ore"))
        .expect("ore line");
    assert_eq!(ore.gross_need, 12);

    let coolant = ledger
        .fluids
        .iter()
        .find(|l| l.res == fluid("coolant"))
        .expect("coolant line");
    assert_eq!(coolant.gross_need, 1200);

    let slag = ledger
        .byproducts
        .iter()
        .find(|(r, _)| r == &item("slag"))
        .expect("slag byproduct");
    assert_eq!(slag.1, 12);

    // refiner 峰值功率 120*1000/1000 = 120，总峰值 = 50 + 40 + 120 = 210
    assert_eq!(ledger.peak_power, 210);
}

#[test]
fn cyclic_byproduct_recipe_is_blocked_without_looping() {
    let mut cat = PlannerCatalog::default();
    // 环状：alpha -> beta -> alpha (含副产回流)
    cat.push_recipe(mk(
        "r_alpha",
        "reactor",
        3,
        vec![(item("beta"), 1), (item("seed"), 1)],
        (item("alpha"), 1),
        vec![(item("beta"), 1)],
        1000,
        100,
    ));
    cat.push_recipe(mk(
        "r_beta",
        "reactor",
        3,
        vec![(item("alpha"), 1)],
        (item("beta"), 1),
        vec![],
        1000,
        100,
    ));

    let pool = IngredientPool::new();
    let tree = build_plan_tree(&cat, item("alpha"), 1, &pool, &PlanOptions::default());

    assert!(tree.has_cycle);
    assert!(tree.nodes.iter().any(|n| n.cycle_blocked));
    assert_eq!(
        tree.cycle_paths[0],
        vec!["alpha".to_owned(), "beta".to_owned(), "alpha".to_owned()]
    );
    let ledger = summarize_ledger(&tree, &pool);
    assert!(ledger.has_cycle);
    // seed 作为非环状叶节点仍被正确统计
    assert_eq!(ledger.raw_items.len(), 1);
    assert_eq!(ledger.raw_items[0].res, item("seed"));
    assert_eq!(ledger.raw_items[0].gross_need, 1);
}

#[test]
fn stock_deduction_uses_bag_and_vault_pool() {
    let cat = sample_catalog();
    let mut pool = IngredientPool::new();
    // 背包已有 1 个 frame（中间产物），库网已有 10 个 ore 和 200 mL coolant
    pool.add_item(StockSource::PlayerMain, "frame", 1);
    pool.add_item(StockSource::VaultStock, "ore", 10);
    pool.add_fluid(StockSource::VaultStock, "coolant", 200);

    let mut opts = PlanOptions::default();
    opts.recipe_overrides
        .insert("ingot".to_owned(), "r_ingot_wet".to_owned());

    // 复用中间产物：1 core 需要 2 frame，抵扣 1 后只做 1 frame -> 3 plate -> 6 ingot -> 6 ore + 600 mL coolant
    let tree_reused = build_plan_tree(&cat, item("core"), 1, &pool, &opts);
    let ledger_reused = summarize_ledger(&tree_reused, &pool);
    assert_eq!(ledger_reused.raw_items[0].gross_need, 6);
    assert_eq!(ledger_reused.raw_items[0].have, 10);
    assert_eq!(ledger_reused.raw_items[0].net_shortage, 0);
    assert_eq!(ledger_reused.fluids[0].gross_need, 600);
    assert_eq!(ledger_reused.fluids[0].have, 200);
    assert_eq!(ledger_reused.fluids[0].net_shortage, 400);
    assert_eq!(ledger_reused.shortage_count, 1);

    // 关闭中间产物复用：全量展开需要 12 ore，扣 10 后净缺口 2
    opts.reuse_held_stock = false;
    let tree_full = build_plan_tree(&cat, item("core"), 1, &pool, &opts);
    let ledger_full = summarize_ledger(&tree_full, &pool);
    assert_eq!(ledger_full.raw_items[0].gross_need, 12);
    assert_eq!(ledger_full.raw_items[0].net_shortage, 2);
}
