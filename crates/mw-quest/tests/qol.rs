//! 任务书便捷规则测试：批量领奖、背包与库网合并提交、卡关与前置自检。

use mw_coord::Coord;
use mw_quest::{
    diagnose_quest, task_targets, Book, ClaimScope, Event, JumpTarget, Layer, Progress, QuestState,
    SubmitPriority, Task,
};

fn sample_book() -> Book {
    let text = r#"{
      "chapters": [
        {"id": "t:a", "title": "甲", "order": 0},
        {"id": "t:b", "title": "乙", "order": 1}
      ],
      "quests": [
        {"id": "t:a1", "chapter": "t:a", "title": "一",
         "tasks": [{"type": "check"}],
         "rewards": [{"type": "item", "item": "ingot_iron", "count": 4}]},
        {"id": "t:a2", "chapter": "t:a", "title": "二",
         "tasks": [{"type": "check"}],
         "rewards": [{"type": "item", "item": "ingot_copper", "count": 8}]},
        {"id": "t:a3", "chapter": "t:a", "title": "三",
         "tasks": [{"type": "check"}],
         "rewards": [{"type": "choice", "options": [{"item": "coal"}, {"item": "charcoal"}]}]},
        {"id": "t:a4", "chapter": "t:a", "title": "四",
         "tasks": [{"type": "check"}],
         "rewards": [{"type": "xp", "amount": 10}, {"type": "coins", "amount": 5}]},
        {"id": "t:b1", "chapter": "t:b", "title": "五",
         "tasks": [{"type": "check"}],
         "rewards": [{"type": "item", "item": "brick", "count": 6}]},
        {"id": "t:sub", "chapter": "t:b", "title": "合并交付",
         "tasks": [
           {"type": "submit", "item": ["ingot_iron", "ingot_steel"], "count": 6},
           {"type": "submit", "item": "ingot_iron", "count": 2}
         ]},
        {"id": "t:sub_mix", "chapter": "t:b", "title": "混合",
         "tasks": [
           {"type": "submit", "item": "ingot_iron", "count": 3},
           {"type": "craft", "item": "gear_iron", "count": 1}
         ]},
        {"id": "t:gate", "chapter": "t:b", "title": "卡关",
         "requires": ["t:a1", "t:a2", "t:a3"], "need": 2,
         "tasks": [
           {"type": "have", "item": ["plate_iron", "plate_steel"], "count": 4},
           {"type": "signal", "key": "made_fluid:sulfur_dioxide/oxygen", "count": 1000},
           {"type": "signal", "key": "made:steel_ingot/coal", "count": 2},
           {"type": "signal", "key": "structure:formed/smelter", "count": 1},
           {"type": "visit", "dimension": "t:far", "at": [100000000000, -42], "radius": 8},
           {"type": "check"}
         ]}
      ]
    }"#;
    let (book, problems) = Book::build([&Layer::from_json(text).unwrap()]);
    assert!(problems.is_empty(), "{problems:?}");
    book
}

#[test]
fn claim_batch_respects_scope_choice_and_never_swallows_when_full() {
    let book = sample_book();
    let mut p = Progress::default();
    for id in ["t:a1", "t:a2", "t:a3", "t:a4", "t:b1"] {
        assert!(p.check(book.quest(id).unwrap(), 10));
    }

    // 背包仅够放 1 组物品奖励：a1 领走，a2 保留待领，a3 为多选一跳过，a4 纯经验/工分不受限，b1 不在本章。
    let mut slots_left = 1usize;
    let batch = p.claim_batch(&book, 7, ClaimScope::Chapter("t:a"), |items| {
        if slots_left >= items.len() {
            slots_left -= items.len();
            true
        } else {
            false
        }
    });
    assert_eq!(batch.claimed, vec!["t:a1", "t:a4"]);
    assert_eq!(batch.deferred, vec!["t:a2"]);
    assert_eq!(batch.skipped_choice, vec!["t:a3"]);
    assert!(batch.has_deferred());
    assert_eq!(batch.outcome.give, vec![("ingot_iron".into(), 4)]);
    assert_eq!(batch.outcome.xp, 10);
    assert_eq!(batch.outcome.coins, 5);

    assert!(!p.claimable(book.quest("t:a1").unwrap(), 7));
    assert!(p.claimable(book.quest("t:a2").unwrap(), 7), "满包不得吞奖");
    assert!(p.claimable(book.quest("t:a3").unwrap(), 7));
    assert!(!p.claimable(book.quest("t:a4").unwrap(), 7));
    assert!(p.claimable(book.quest("t:b1").unwrap(), 7));

    // 清空背包后再按全书领取，补领 a2 与 b1，a3 仍待玩家手动选择。
    let second = p.claim_batch(&book, 7, ClaimScope::All, |_| true);
    assert_eq!(second.claimed, vec!["t:a2", "t:b1"]);
    assert!(second.deferred.is_empty());
    assert_eq!(second.skipped_choice, vec!["t:a3"]);
    assert!(!p.claimable(book.quest("t:a2").unwrap(), 7));
    assert!(!p.claimable(book.quest("t:b1").unwrap(), 7));

    // 存档兼容性：序列化后可完整往返。
    let saved = serde_json::to_string(&p).unwrap();
    assert_eq!(serde_json::from_str::<Progress>(&saved).unwrap(), p);
}

#[test]
fn submit_plan_prioritizes_sources_and_avoids_double_spend() {
    let book = sample_book();
    let q = book.quest("t:sub").unwrap();
    let p = Progress::default();

    let bag = |k: &str| match k {
        "ingot_iron" => 3,
        "ingot_steel" => 2,
        _ => 0,
    };
    let net = |k: &str| match k {
        "ingot_iron" => 4,
        "ingot_steel" => 5,
        _ => 0,
    };

    // 只读预演：优先库网时先耗尽库网的可接受键（iron 4 + steel 2 = 6），第二条 iron 2 从背包取。
    let net_plan = p.plan_submit(q, bag, net, SubmitPriority::NetworkFirst);
    assert_eq!(
        net_plan.from_network,
        vec![("ingot_iron".into(), 4), ("ingot_steel".into(), 2)]
    );
    assert_eq!(net_plan.from_bag, vec![("ingot_iron".into(), 2)]);
    assert!(net_plan.shortfalls.is_empty());
    assert!(net_plan.completes);
    assert_eq!(net_plan.total_taken(), 8);
    assert_eq!(p.count(q, &q.tasks[0]), 0, "预演不得修改进度");

    // 优先背包：第一条 iron 3 + steel 2 + 库网 iron 1，第二条从库网取剩余 iron 2。
    let mut p_bag = Progress::default();
    let bag_plan = p_bag.submit_from_sources(q, bag, net, SubmitPriority::BagFirst, 50);
    assert_eq!(
        bag_plan.from_bag,
        vec![("ingot_iron".into(), 3), ("ingot_steel".into(), 2)]
    );
    assert_eq!(bag_plan.from_network, vec![("ingot_iron".into(), 3)]);
    assert!(bag_plan.shortfalls.is_empty());
    assert!(bag_plan.completes);
    assert_eq!(p_bag.state(q), QuestState::Done);

    // 库存不足时汇报缺口且不完成。
    let mut p_short = Progress::default();
    let short_plan = p_short.submit_from_sources(
        q,
        |k| u32::from(k == "ingot_iron") * 2,
        |_| 0,
        SubmitPriority::BagFirst,
        60,
    );
    assert_eq!(short_plan.from_bag, vec![("ingot_iron".into(), 2)]);
    assert!(short_plan.from_network.is_empty());
    assert!(!short_plan.completes);
    assert_eq!(short_plan.shortfalls.len(), 2);
    assert_eq!(short_plan.shortfalls[0].remaining, 4);
    assert_eq!(short_plan.shortfalls[1].remaining, 2);

    // 存在未完成的非交付条件时，即便交付凑齐也不完成任务。
    let mix = book.quest("t:sub_mix").unwrap();
    let mut p_mix = Progress::default();
    let mix_plan = p_mix.submit_from_sources(mix, |_| 10, |_| 0, SubmitPriority::BagFirst, 70);
    assert_eq!(mix_plan.from_bag, vec![("ingot_iron".into(), 3)]);
    assert!(mix_plan.shortfalls.is_empty());
    assert!(!mix_plan.completes);
    assert_eq!(p_mix.state(mix), QuestState::Open);
}

#[test]
fn submit_from_sources_ignores_locked_and_done_quests() {
    let book = sample_book();
    let gate = book.quest("t:gate").unwrap();
    let p = Progress::default();
    let plan = p.plan_submit(gate, |_| 99, |_| 99, SubmitPriority::NetworkFirst);
    assert!(plan.is_empty());
    assert!(!plan.completes);
}

#[test]
fn diagnose_reports_missing_prerequisites_and_jump_targets() {
    let book = sample_book();
    assert!(diagnose_quest(&book, &Progress::default(), "t:missing").is_none());

    let mut p = Progress::default();
    p.check(book.quest("t:a1").unwrap(), 1);
    let diag = diagnose_quest(&book, &p, "t:gate").unwrap();
    assert!(diag.is_blocked());
    assert_eq!(diag.state, QuestState::Locked);
    assert_eq!(diag.missing_requires, vec!["t:a2", "t:a3"]);
    assert_eq!(diag.requires_needed, 1);
    assert_eq!(diag.incomplete_tasks.len(), 6);

    assert_eq!(
        diag.incomplete_tasks[0].targets,
        vec![
            JumpTarget::Item("plate_iron".into()),
            JumpTarget::Item("plate_steel".into())
        ]
    );
    assert_eq!(
        diag.incomplete_tasks[1].targets,
        vec![JumpTarget::Fluid("sulfur_dioxide".into())]
    );
    assert_eq!(
        diag.incomplete_tasks[2].targets,
        vec![JumpTarget::Item("steel_ingot".into())]
    );
    assert_eq!(
        diag.incomplete_tasks[3].targets,
        vec![JumpTarget::Signal("structure:formed/smelter".into())]
    );
    let expected_x: Coord = 100_000_000_000;
    assert_eq!(
        diag.incomplete_tasks[4].targets,
        vec![JumpTarget::Dimension {
            dimension: "t:far".into(),
            at: Some([expected_x, -42]),
            radius: 8
        }]
    );
    assert!(diag.incomplete_tasks[5].targets.is_empty());

    // 满足 need=2 后不再卡关，且完成部分条件后缺口减少。
    p.check(book.quest("t:a2").unwrap(), 2);
    p.record(&book, Event::Signal("structure:formed/smelter", 1), 3);
    let open_diag = diagnose_quest(&book, &p, "t:gate").unwrap();
    assert!(!open_diag.is_blocked());
    assert_eq!(open_diag.state, QuestState::Open);
    assert_eq!(open_diag.requires_needed, 0);
    assert_eq!(open_diag.incomplete_tasks.len(), 5);
}

#[test]
fn task_targets_handles_block_and_mob_tasks() {
    let place = Task::Place {
        block: mw_quest::Keys::One("furnace".into()),
        count: 1,
    };
    let kill = Task::Kill {
        mob: mw_quest::Keys::Any(vec!["slime".into(), "beetle".into()]),
        count: 2,
    };
    assert_eq!(
        task_targets(&place),
        vec![JumpTarget::Block("furnace".into())]
    );
    assert_eq!(
        task_targets(&kill),
        vec![
            JumpTarget::Mob("slime".into()),
            JumpTarget::Mob("beetle".into())
        ]
    );
}
