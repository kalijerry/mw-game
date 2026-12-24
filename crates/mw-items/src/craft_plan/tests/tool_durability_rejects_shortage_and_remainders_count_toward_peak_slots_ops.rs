//! 从 `tests` 拆出：`tool_durability_rejects_shortage_and_remainders_count_toward_peak_slots`、`hand_tier_blocks_workbench_and_splits_smelter_steps`。

use super::*;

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
