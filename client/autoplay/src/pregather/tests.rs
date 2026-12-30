//! `pregather` 单元测试：共享中间料合并、`out > 1` 余量复用、工位/工具/燃料倒推与防循环。

use super::*;
use crate::know::{How, Way};
use mw_items::ItemRegistry;
use mw_world::{BlockId, ToolKind};

const KEYS: &[&str] = &[
    "log",
    "plank",
    "stick",
    "cobble",
    "coal",
    "copper_ore",
    "copper_ingot",
    "iron_ore",
    "iron_ingot",
    "zinc_ore",
    "ingot_zinc",
    "gear",
    "iron_plate",
    "linkage",
    "drive_shaft",
    "alloyer_t1",
    "ingot_brass",
    "assembler",
    "anvil",
    "furnace",
];

fn make_items() -> ItemRegistry {
    let mut rows: Vec<String> = KEYS
        .iter()
        .map(|k| format!(r#"{{"key":"{k}","name":"{k}","category":"material"}}"#))
        .collect();
    rows.push(r#"{"key":"wooden_pick","name":"wp","category":"tool","max_stack":1,"tool":{"kind":"pickaxe","tier":1,"speed_pct":100,"max_durability":60}}"#.into());
    rows.push(r#"{"key":"copper_pick","name":"cp","category":"tool","max_stack":1,"tool":{"kind":"pickaxe","tier":2,"speed_pct":120,"max_durability":120}}"#.into());
    let json = format!(r#"{{"items":[{}]}}"#, rows.join(","));
    ItemRegistry::from_json(&json).expect("valid items")
}

fn way(how: How, inputs: &[(&str, u32)], out: u32, secs: f64) -> Way {
    Way {
        how,
        inputs: inputs.iter().map(|(k, n)| ((*k).to_owned(), *n)).collect(),
        out,
        secs,
    }
}

fn make_book(items: &ItemRegistry) -> Book {
    let mut b = Book::empty();
    let pick1 = Some((ToolKind::Pickaxe, 1));
    let pick2 = Some((ToolKind::Pickaxe, 2));
    for (k, how, inputs, out, secs) in [
        ("log", How::Dig(BlockId(1), None), &[][..], 1, 5.0),
        ("cobble", How::Dig(BlockId(2), None), &[], 1, 2.0),
        ("coal", How::Dig(BlockId(3), pick1), &[], 1, 8.0),
        ("copper_ore", How::Dig(BlockId(4), pick1), &[], 1, 10.0),
        ("iron_ore", How::Dig(BlockId(5), pick2), &[], 1, 10.0),
        ("zinc_ore", How::Dig(BlockId(6), pick2), &[], 1, 15.0),
        ("plank", How::Grid("plank".into()), &[("log", 1)], 4, 1.0),
        ("stick", How::Grid("stick".into()), &[("plank", 2)], 4, 1.0),
        (
            "furnace",
            How::Grid("furnace".into()),
            &[("cobble", 8)],
            1,
            1.0,
        ),
        (
            "wooden_pick",
            How::Grid("wp".into()),
            &[("plank", 3), ("stick", 2)],
            1,
            1.0,
        ),
        (
            "copper_ingot",
            How::Smelt("sc".into()),
            &[("copper_ore", 1)],
            1,
            4.0,
        ),
        (
            "iron_ingot",
            How::Smelt("si".into()),
            &[("iron_ore", 1)],
            1,
            4.0,
        ),
        (
            "ingot_zinc",
            How::Smelt("sz".into()),
            &[("zinc_ore", 1)],
            1,
            4.0,
        ),
        (
            "copper_pick",
            How::Grid("cp".into()),
            &[("copper_ingot", 3), ("stick", 2)],
            1,
            1.0,
        ),
        (
            "gear",
            How::Grid("gear".into()),
            &[("iron_ingot", 4)],
            1,
            1.0,
        ),
        (
            "iron_plate",
            How::Machine("anvil".into(), "fp".into()),
            &[("iron_ingot", 3)],
            1,
            2.0,
        ),
        (
            "linkage",
            How::Grid("link".into()),
            &[("stick", 1), ("copper_ingot", 1), ("iron_ingot", 1)],
            1,
            1.0,
        ),
        (
            "drive_shaft",
            How::Grid("ds".into()),
            &[("plank", 2), ("iron_ingot", 1)],
            1,
            1.0,
        ),
        (
            "alloyer_t1",
            How::Machine("assembler".into(), "sa".into()),
            &[
                ("gear", 2),
                ("iron_plate", 4),
                ("linkage", 1),
                ("drive_shaft", 1),
            ],
            1,
            5.0,
        ),
        (
            "ingot_brass",
            How::Machine("alloyer_t1".into(), "ab".into()),
            &[("copper_ingot", 3), ("ingot_zinc", 1)],
            1,
            5.0,
        ),
    ] {
        b.add(k, way(how, inputs, out, secs));
    }
    b.mark_stocked(items, "assembler");
    b.mark_stocked(items, "anvil");
    b.price(items);
    b
}

fn leaf_want(plan: &GatherPlan, key: &str) -> u32 {
    plan.leaves
        .iter()
        .find(|l| l.item == key)
        .map_or(0, |l| l.want)
}

#[test]
fn merges_shared_iron_wood_and_fuel_for_alloyer() {
    let items = make_items();
    let book = make_book(&items);
    let avail = |k: &str| u32::from(k == "iron_ore") * 2;
    let has_station = |s: &str| matches!(s, "assembler" | "anvil");
    let tool_tier = |_: ToolKind| Some(2);
    let dist = |b: BlockId| Some((b.0 as f32) * 5.0);
    let burn = |k: &str| (k == "coal").then_some(80.0);
    let env = PlanEnv {
        book: &book,
        items: &items,
        avail: &avail,
        has_station: &has_station,
        tool_tier: &tool_tier,
        block_dist: &dist,
        fuel_burn_secs: &burn,
    };
    let plan = plan_bundle(&[("alloyer_t1", 1)], &env);
    // 2*4 + 4*3 + 1 + 1 = 22 iron_ore；已有 2，总目标仍为 22，不重复叠加。
    assert_eq!(leaf_want(&plan, "iron_ore"), 22);
    assert_eq!(leaf_want(&plan, "copper_ore"), 1);
    // stick×1(2 plank) + drive_shaft(2 plank) = 4 plank = 1 log。
    assert_eq!(leaf_want(&plan, "log"), 1);
    // 22 iron + 1 copper = 23 炉次 * 4s = 92s；按 coal 80s 需 2 块煤。
    assert_eq!(leaf_want(&plan, "coal"), 2);
    assert!(plan.stations.contains("furnace"));
    assert_eq!(leaf_want(&plan, "cobble"), 8);
    assert!(plan.pinned.contains_key("alloyer_t1"));
    assert!(plan.pinned.contains_key("iron_ingot"));
    assert!(!plan.pinned.contains_key("iron_ore"));
}

#[test]
fn bootstraps_missing_tools_and_orders_lower_tier_first() {
    let items = make_items();
    let book = make_book(&items);
    let avail = |_: &str| 0;
    let has_station = |s: &str| matches!(s, "alloyer_t1" | "furnace");
    let tool_tier = |_: ToolKind| None;
    let dist = |_: BlockId| Some(12.0);
    let burn = |k: &str| (k == "coal").then_some(80.0);
    let env = PlanEnv {
        book: &book,
        items: &items,
        avail: &avail,
        has_station: &has_station,
        tool_tier: &tool_tier,
        block_dist: &dist,
        fuel_burn_secs: &burn,
    };
    let plan = plan_bundle(&[("ingot_brass", 4)], &env);
    assert_eq!(leaf_want(&plan, "zinc_ore"), 4);
    // 4*3 copper_ingot + copper_pick(3 copper_ingot) = 15 copper_ore。
    assert_eq!(leaf_want(&plan, "copper_ore"), 15);
    // copper_pick 需 stick×2(2 plank) + wooden_pick(3 plank + stick×2 -> 5 plank) = 7 plank -> 2 log。
    assert_eq!(leaf_want(&plan, "log"), 2);
    let idx = |k: &str| plan.leaves.iter().position(|l| l.item == k).unwrap();
    assert!(idx("log") < idx("copper_ore"));
    assert!(idx("copper_ore") < idx("zinc_ore"));
}

#[test]
fn pools_surplus_from_multi_output_recipes_without_overmining() {
    let items = make_items();
    let book = make_book(&items);
    let avail = |_: &str| 0;
    let has_station = |_: &str| true;
    let tool_tier = |_: ToolKind| Some(2);
    let dist = |_: BlockId| Some(10.0);
    let burn = |_: &str| None;
    let env = PlanEnv {
        book: &book,
        items: &items,
        avail: &avail,
        has_station: &has_station,
        tool_tier: &tool_tier,
        block_dist: &dist,
        fuel_burn_secs: &burn,
    };
    // 两个 stick 需求各 2 件：合并后只做 1 炉 stick（出 4 件），仅耗 2 plank（1 log）。
    let plan = plan_bundle(&[("stick", 2), ("stick", 2)], &env);
    assert_eq!(leaf_want(&plan, "log"), 1);
}
