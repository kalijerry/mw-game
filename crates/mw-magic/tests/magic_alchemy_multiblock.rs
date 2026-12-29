//! 自动化注魔/炼金多方块状态机与双线互促催化规则测试。
//! 覆盖：正常自动投料与回收（含副产）、稳定度与科技稳定器压制、失稳阻断与掉电回滚守恒、
//! 时间切分不变性，以及双线互促可选查询与纯工业无锁回退。

use mw_magic::magic_alchemy_multiblock::{
    evaluate_stability, AbortReason, AlchemyMultiblock, AlchemyRecipe, FeedResult, InstabilityRisk,
    MultiblockError, MultiblockPhase, StabilizerSpec, STABILIZER_T1_BONUS, STABILIZER_T2_BONUS,
};
use mw_magic::magic_cross_catalyst::{
    all_rules_optional, effective_duration_ms, effective_power_pct, find_rule, rules_for_direction,
    rules_for_target, time_saved_pct, CatalystDirection, CROSS_CATALYST_RULES,
};
use mw_magic::{Essence, Spectrum, MAX_SIDE};

fn symmetric_recipe(required: i32, process_ms: u64) -> AlchemyRecipe {
    let mut side: [Option<String>; MAX_SIDE] = Default::default();
    side[0] = Some("iron_ingot".into());
    side[4] = Some("iron_ingot".into());
    AlchemyRecipe {
        id: "alloy_prism".into(),
        main_item: "quartz".into(),
        side,
        essence_need: Spectrum::new(&[(Essence::Heat, 8), (Essence::Cast, 4)]),
        required_stability: required,
        process_ms,
        output_item: "prism_core".into(),
        output_count: 2,
        byproduct: Some(("slag".into(), 1)),
    }
}

fn asymmetric_recipe(required: i32, process_ms: u64) -> AlchemyRecipe {
    let mut side: [Option<String>; MAX_SIDE] = Default::default();
    side[0] = Some("iron_ingot".into());
    side[1] = Some("coke".into());
    AlchemyRecipe {
        id: "unstable_prism".into(),
        main_item: "quartz".into(),
        side,
        essence_need: Spectrum::new(&[(Essence::Flow, 6)]),
        required_stability: required,
        process_ms,
        output_item: "prism_core".into(),
        output_count: 1,
        byproduct: None,
    }
}

#[test]
fn normal_auto_feed_process_and_collect_with_byproduct() {
    let mut mb = AlchemyMultiblock::new(0);
    let stab = mb.start(symmetric_recipe(50, 1_000)).unwrap();
    assert_eq!(stab.base.value, 50);
    assert_eq!(stab.risk, InstabilityRisk::Stable);
    assert_eq!(mb.phase(), MultiblockPhase::Loading);

    // 自动投料：先主料再副料，多余物品拒绝。
    assert_eq!(mb.feed_item("iron_ingot"), FeedResult::Side(1));
    assert_eq!(mb.feed_item("quartz"), FeedResult::Main);
    assert_eq!(mb.feed_item("iron_ingot"), FeedResult::Side(5));
    assert_eq!(mb.feed_item("iron_ingot"), FeedResult::Rejected);

    // 谐质不足时停留 Loading。
    let mut part = Spectrum::new(&[(Essence::Heat, 5)]);
    assert!(!mb.feed_essence(&mut part));
    assert_eq!(mb.step(500), MultiblockPhase::Loading);

    // 补齐谐质后推进至完成。
    let mut rest = Spectrum::new(&[(Essence::Heat, 10), (Essence::Cast, 10)]);
    assert!(mb.feed_essence(&mut rest));
    assert_eq!(rest[Essence::Heat], 7);
    assert_eq!(rest[Essence::Cast], 6);

    assert_eq!(
        mb.step(400),
        MultiblockPhase::Processing { elapsed_ms: 400 }
    );
    assert_eq!(mb.step(600), MultiblockPhase::Completed);
    assert!(mb.view().has_output);

    let out = mb.collect_outputs();
    assert_eq!(
        out.items,
        vec![("prism_core".into(), 2), ("slag".into(), 1)]
    );
    assert_eq!(mb.phase(), MultiblockPhase::Idle);
    assert!(mb.collect_outputs().is_empty(), "重复回收必须为空");
}

#[test]
fn time_cutting_is_invariant() {
    let run = |step_ms: u64, steps: usize| {
        let mut mb = AlchemyMultiblock::new(0);
        mb.start(symmetric_recipe(50, 1_000)).unwrap();
        mb.feed_item("quartz");
        mb.feed_item("iron_ingot");
        mb.feed_item("iron_ingot");
        let mut sup = Spectrum::new(&[(Essence::Heat, 8), (Essence::Cast, 4)]);
        mb.feed_essence(&mut sup);
        for _ in 0..steps {
            mb.step(step_ms);
        }
        mb
    };
    assert_eq!(run(1_000, 1), run(100, 10));
    assert_eq!(run(500, 2), run(250, 4));
}

#[test]
fn stabilizer_suppression_lifts_risk_and_handles_unpowered_units() {
    let t1 = StabilizerSpec::for_tier(1).unwrap();
    let t2 = StabilizerSpec::for_tier(2).unwrap();
    assert!(StabilizerSpec::for_tier(3).is_none());
    assert_eq!(
        StabilizerSpec::total_suppression(&[(t1, true), (t2, false)]),
        STABILIZER_T1_BONUS
    );
    assert_eq!(
        StabilizerSpec::total_suppression(&[(t1, true), (t2, true)]),
        STABILIZER_T1_BONUS + STABILIZER_T2_BONUS
    );

    // 基础稳定度 = 40 - 15*2 = 10；要求 50 -> 缺口 40（危急）。
    let mut side: [Option<&str>; MAX_SIDE] = Default::default();
    side[0] = Some("iron_ingot");
    side[1] = Some("coke");
    let raw = evaluate_stability(&side, 50, 0);
    assert_eq!(raw.deficit, 40);
    assert_eq!(raw.risk, InstabilityRisk::Critical);
    assert!(raw.risk.is_blocked());
    assert_eq!(raw.unpaired, vec![1, 2]);

    // 加一级稳定器 +15 -> 有效 25，缺口 25（高度失稳，不再阻断）。
    let mild = evaluate_stability(&side, 50, t1.suppression);
    assert_eq!(mild.effective, 25);
    assert_eq!(mild.risk, InstabilityRisk::High);
    assert!(!mild.risk.is_blocked());

    // 一级 + 二级共 +45 -> 有效 55，稳定。
    let ok = evaluate_stability(&side, 50, t1.suppression + t2.suppression);
    assert!(ok.ok());
    assert_eq!(ok.risk, InstabilityRisk::Stable);
}

#[test]
fn critical_instability_blocks_start_and_drop_triggers_exact_rollback() {
    // 无稳定器时危急失稳直接拒绝开工。
    let mut blocked = AlchemyMultiblock::new(0);
    let err = blocked.start(asymmetric_recipe(50, 1_000)).unwrap_err();
    assert!(matches!(err, MultiblockError::CriticalInstability(_)));
    assert_eq!(blocked.phase(), MultiblockPhase::Idle);

    // 带二级稳定器可启动并进入加工。
    let mut mb = AlchemyMultiblock::new(STABILIZER_T2_BONUS);
    let stab = mb.start(asymmetric_recipe(50, 1_000)).unwrap();
    assert_eq!(stab.risk, InstabilityRisk::Mild);
    mb.feed_item("quartz");
    mb.feed_item("iron_ingot");
    mb.feed_item("coke");
    let mut sup = Spectrum::new(&[(Essence::Flow, 6)]);
    assert!(mb.feed_essence(&mut sup));
    assert_eq!(
        mb.step(300),
        MultiblockPhase::Processing { elapsed_ms: 300 }
    );

    // 加工中途稳定器掉电 -> 危急失稳 -> 中止并全量回滚。
    mb.set_stabilizer_bonus(0);
    assert_eq!(
        mb.step(100),
        MultiblockPhase::Aborted {
            reason: AbortReason::StabilityDropped
        }
    );
    assert!(mb.view().has_rollback);
    let rb = mb.collect_rollback();
    assert_eq!(
        rb.items,
        vec![
            ("quartz".into(), 1),
            ("iron_ingot".into(), 1),
            ("coke".into(), 1)
        ]
    );
    assert_eq!(rb.essence[Essence::Flow], 6);
    assert_eq!(mb.phase(), MultiblockPhase::Idle);
    assert!(mb.collect_rollback().is_empty(), "重复回收回滚必须为空");
}

#[test]
fn cross_catalyst_rules_are_optional_and_fall_back_to_baseline() {
    assert!(!CROSS_CATALYST_RULES.is_empty());
    assert!(all_rules_optional(), "互促规则不得强绑主线纯工业");

    let magic_to_tech: Vec<_> = rules_for_direction(CatalystDirection::MagicBoostsTech).collect();
    let tech_to_magic: Vec<_> = rules_for_direction(CatalystDirection::TechBoostsMagic).collect();
    assert!(!magic_to_tech.is_empty());
    assert!(!tech_to_magic.is_empty());

    let steel = find_rule("steel_heat_catalyst").unwrap();
    assert_eq!(rules_for_target("ingot_steel").count(), 1);
    assert_eq!(effective_duration_ms(steel, 0), (8_000, 0));
    assert_eq!(effective_power_pct(steel, 0), 100);
    assert_eq!(effective_duration_ms(steel, 3), (8_000, 0));
    assert_eq!(effective_duration_ms(steel, 4), (5_000, 4));
    assert_eq!(effective_power_pct(steel, 4), 85);
    assert_eq!(time_saved_pct(steel), 37);

    let coil = find_rule("dissolve_coil_boost").unwrap();
    assert_eq!(effective_duration_ms(coil, 1), (3_000, 1));
    assert_eq!(effective_power_pct(coil, 1), 100);
    assert_eq!(time_saved_pct(coil), 40);
}
