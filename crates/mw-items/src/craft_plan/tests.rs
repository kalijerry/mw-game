//! 连锁合成纯规划器单测：多层拓扑、满包自动分批、不可堆叠、工具耐久、容器返还与工位边界。

use super::*;
use crate::bom::{BomRules, BomTarget};
use crate::bookmark::PreferredRecipe;
use crate::fill_plan::FillSnapshot;
use crate::flow::FlowBook;
use crate::item::{ItemRegistry, ItemStack};
use crate::player::PlayerInv;
use crate::recipe::RecipeRegistry;

fn fixture() -> (ItemRegistry, RecipeRegistry, FlowBook) {
    let items_json = r#"{"items":[
        {"key":"log","name":"原木","category":"material","max_stack":64},
        {"key":"plank","name":"木板","category":"material","max_stack":64},
        {"key":"stick","name":"木棍","category":"material","max_stack":64},
        {"key":"iron_ore","name":"铁矿","category":"material","max_stack":64},
        {"key":"iron_ingot","name":"铁锭","category":"material","max_stack":64},
        {"key":"gear_wheel","name":"铁齿轮","category":"material","max_stack":64},
        {"key":"device","name":"成品装置","category":"tool","max_stack":64},
        {"key":"blade","name":"单堆长刃","category":"tool","max_stack":1},
        {"key":"water_jug","name":"水壶","category":"material","max_stack":16},
        {"key":"empty_jug","name":"空壶","category":"material","max_stack":16},
        {"key":"dough","name":"面团","category":"material","max_stack":64},
        {"key":"shears","name":"剪刀","category":"tool","max_stack":1,"tool":{"kind":"shears","tier":1,"speed_pct":200,"max_durability":3}},
        {"key":"cloth","name":"布片","category":"material","max_stack":64},
        {"key":"stone","name":"石头","category":"material","max_stack":64}
    ]}"#;
    let recipes_json = r#"{"recipes":[
        {"id":"r_plank","station":"hand","shapeless":["log"],"output":{"item":"plank","count":4}},
        {"id":"r_stick","station":"hand","shape":["p","p"],"key":{"p":"plank"},"output":{"item":"stick","count":4}},
        {"id":"r_smelt_iron","station":"furnace","inputs":[{"item":"iron_ore","count":1}],"time_ms":2000,"energy":10,"output":{"item":"iron_ingot","count":1}},
        {"id":"r_gear","station":"workbench","shape":[" i ","isi"," i "],"key":{"i":"iron_ingot","s":"stick"},"output":{"item":"gear_wheel","count":1}},
        {"id":"r_device","station":"workbench","shape":["pgp","gsg","pgp"],"key":{"p":"plank","g":"gear_wheel","s":"stick"},"output":{"item":"device","count":1}},
        {"id":"r_blade","station":"workbench","shape":["i","i","s"],"key":{"i":"iron_ingot","s":"stick"},"output":{"item":"blade","count":1}},
        {"id":"r_dough","station":"hand","shapeless":["water_jug"],"output":{"item":"dough","count":1}},
        {"id":"r_cloth","station":"hand","shapeless":["shears","plank"],"output":{"item":"cloth","count":1}}
    ]}"#;
    let reg = ItemRegistry::from_json(items_json).unwrap();
    let recipes = RecipeRegistry::from_json(&reg, recipes_json).unwrap();
    let book = FlowBook::new(&reg, &recipes, &[]);
    (reg, recipes, book)
}

#[test]
fn multi_layer_topological_chain_crafts_device_from_logs_and_ingots() {
    let (reg, recipes, book) = fixture();
    let mut player = PlayerInv::new();
    player
        .inv
        .set(0, Some(ItemStack::new(reg.id("log").unwrap(), 4)));
    player
        .inv
        .set(1, Some(ItemStack::new(reg.id("iron_ingot").unwrap(), 16)));
    let snap = FillSnapshot::from_player(&player, &[]);
    let plan = plan_chain_targets(
        &book,
        &reg,
        &recipes,
        &snap,
        &[BomTarget::new("device", 1)],
        &PreferredRecipe::new(),
        WorkstationTier::Workbench3x3,
        ChainModeKind::Once,
        true,
        &BomRules::default(),
    )
    .unwrap();
    let ids: Vec<&str> = plan.steps.iter().map(|s| s.recipe_id.as_str()).collect();
    assert_eq!(ids, vec!["r_plank", "r_stick", "r_gear", "r_device"]);
    assert!(plan.blocked_machine_steps.is_empty());
    let sim = simulate_chain_spec(
        &reg,
        &recipes,
        &snap,
        &plan.to_spec(vec![]),
        &BomRules::default(),
    )
    .unwrap();
    let dev_count: u32 = sim
        .inv
        .iter()
        .flatten()
        .filter(|s| s.item == reg.id("device").unwrap())
        .map(|s| s.count)
        .sum();
    assert_eq!(dev_count, 1);
}

#[test]
fn tight_slots_auto_chunk_or_reject_cleanly_with_exact_need() {
    let (reg, recipes, book) = fixture();
    let mut player = PlayerInv::new();
    let stone = reg.id("stone").unwrap();
    for i in 0..player.inv.len() {
        player.inv.set(i, Some(ItemStack::new(stone, 64)));
    }
    // 仅留 3 格空位 + 1 格原木：批量做 64 份 stick 需要中间 32 木板（1 格），
    // 若做 32×stick（需要 16 批 r_stick = 64 stick、8 批 r_plank = 32 plank，放得下）。
    // 换成需求 3 格的 3 件不可堆叠 blade，仅留 2 格空位 → 精确拒绝并报告 need_slots = 3。
    player
        .inv
        .set(0, Some(ItemStack::new(reg.id("iron_ingot").unwrap(), 10)));
    player
        .inv
        .set(1, Some(ItemStack::new(reg.id("stick").unwrap(), 10)));
    player.inv.set(2, None);
    player.inv.set(3, None);
    let snap = FillSnapshot::from_player(&player, &[]);
    let err = plan_chain_targets(
        &book,
        &reg,
        &recipes,
        &snap,
        &[BomTarget::new("blade", 3)],
        &PreferredRecipe::new(),
        WorkstationTier::Workbench3x3,
        ChainModeKind::Once,
        true,
        &BomRules::default(),
    )
    .unwrap();
    // 自动分批后安全落地 2 份，汇报剩余 1 份，绝不丢物！
    assert_eq!(err.preflight.executed_batches, 2);
    assert_eq!(err.preflight.remaining_batches, 1);

    // 背包仅剩 0 空位且输入堆不会清零 → 连 1 份都放不下，精确拒绝 need_slots = 1, have_slots = 0。
    player.inv.set(2, Some(ItemStack::new(stone, 64)));
    player.inv.set(3, Some(ItemStack::new(stone, 64)));
    let snap_full = FillSnapshot::from_player(&player, &[]);
    let rej = plan_chain_targets(
        &book,
        &reg,
        &recipes,
        &snap_full,
        &[BomTarget::new("blade", 1)],
        &PreferredRecipe::new(),
        WorkstationTier::Workbench3x3,
        ChainModeKind::Once,
        true,
        &BomRules::default(),
    )
    .unwrap_err();
    assert_eq!(
        rej,
        PreflightError::InsufficientSpace {
            need_slots: 1,
            have_slots: 0
        }
    );
}

#[test]
fn tool_durability_rejects_shortage_and_remainders_count_toward_peak_slots() {
    let (reg, recipes, book) = fixture();
    let mut player = PlayerInv::new();
    player
        .inv
        .set(0, Some(ItemStack::new(reg.id("shears").unwrap(), 1)));
    player
        .inv
        .set(1, Some(ItemStack::new(reg.id("plank").unwrap(), 10)));
    let snap = FillSnapshot::from_player(&player, &[]);
    let err = plan_chain_targets(
        &book,
        &reg,
        &recipes,
        &snap,
        &[BomTarget::new("cloth", 5)],
        &PreferredRecipe::new(),
        WorkstationTier::Hand2x2,
        ChainModeKind::Once,
        true,
        &BomRules::default(),
    )
    .unwrap_err();
    assert_eq!(
        err,
        PreflightError::InsufficientDurability {
            tool_key: "shears".into(),
            need: 5,
            have: 3,
        }
    );

    // 容器返还物：空壶必须计入峰值空位并准确回流。
    let mut rules = BomRules::default();
    rules
        .container_remainders
        .insert("water_jug".into(), "empty_jug".into());
    let mut p2 = PlayerInv::new();
    let stone = reg.id("stone").unwrap();
    for i in 0..p2.inv.len() {
        p2.inv.set(i, Some(ItemStack::new(stone, 64)));
    }
    // 2 个水壶占 1 格且只消耗 1 个 → 不清零，产出 dough + empty_jug 共需 2 空位；仅给 1 空位应拒绝！
    p2.inv
        .set(0, Some(ItemStack::new(reg.id("water_jug").unwrap(), 2)));
    p2.inv.set(1, None);
    let snap_tight = FillSnapshot::from_player(&p2, &[]);
    let space_err = plan_chain_targets(
        &book,
        &reg,
        &recipes,
        &snap_tight,
        &[BomTarget::new("dough", 1)],
        &PreferredRecipe::new(),
        WorkstationTier::Hand2x2,
        ChainModeKind::Once,
        true,
        &rules,
    )
    .unwrap_err();
    assert_eq!(
        space_err,
        PreflightError::InsufficientSpace {
            need_slots: 2,
            have_slots: 1
        }
    );
    p2.inv.set(2, None);
    let snap_ok = FillSnapshot::from_player(&p2, &[]);
    let ok = plan_chain_targets(
        &book,
        &reg,
        &recipes,
        &snap_ok,
        &[BomTarget::new("dough", 1)],
        &PreferredRecipe::new(),
        WorkstationTier::Hand2x2,
        ChainModeKind::Once,
        true,
        &rules,
    )
    .unwrap();
    assert_eq!(ok.preflight.remainders.get("empty_jug"), Some(&1));
}

#[test]
fn hand_tier_blocks_workbench_and_splits_smelter_steps() {
    let (reg, recipes, book) = fixture();
    let mut player = PlayerInv::new();
    player
        .inv
        .set(0, Some(ItemStack::new(reg.id("log").unwrap(), 4)));
    player
        .inv
        .set(1, Some(ItemStack::new(reg.id("iron_ore").unwrap(), 16)));
    let snap = FillSnapshot::from_player(&player, &[]);
    // 2×2 随身请求工作台配方 → NeedsWorkbench
    let err = plan_chain_targets(
        &book,
        &reg,
        &recipes,
        &snap,
        &[BomTarget::new("gear_wheel", 1)],
        &PreferredRecipe::new(),
        WorkstationTier::Hand2x2,
        ChainModeKind::Once,
        true,
        &BomRules::default(),
    )
    .unwrap_err();
    assert_eq!(
        err,
        PreflightError::NeedsWorkbench {
            recipe_id: "r_gear".into()
        }
    );
    // 3×3 工作台下只有铁矿没有铁锭：可手搓段（r_plank, r_stick）进入 steps，熔炉与下游标为 blocked_machine_steps。
    let plan = plan_chain_targets(
        &book,
        &reg,
        &recipes,
        &snap,
        &[BomTarget::new("gear_wheel", 1)],
        &PreferredRecipe::new(),
        WorkstationTier::Workbench3x3,
        ChainModeKind::Once,
        true,
        &BomRules::default(),
    )
    .unwrap();
    let exec_ids: Vec<&str> = plan.steps.iter().map(|s| s.recipe_id.as_str()).collect();
    assert_eq!(exec_ids, vec!["r_plank", "r_stick"]);
    assert!(plan
        .blocked_machine_steps
        .iter()
        .any(|b| b.recipe_id.as_deref() == Some("r_smelt_iron")));
}
