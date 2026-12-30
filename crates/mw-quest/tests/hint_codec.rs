//! 任务书一键领奖汇总、卡关原因诊断与目标直跳算料请求编解码测试。

use mw_coord::Coord;
use mw_quest::{
    build_quest_hint, BlockerReason, Book, CalcJumpRequest, CalcTargetKind, ClaimScope, Event,
    HintStage, JumpTarget, Layer, Progress, QuestHint, MAX_HINT_BYTES,
};

fn sample_book() -> Book {
    let text = r#"{
      "chapters": [
        {"id": "h:a", "title": "甲", "order": 0}
      ],
      "quests": [
        {"id": "h:a1", "chapter": "h:a", "title": "一",
         "tasks": [{"type": "check"}],
         "rewards": [{"type": "item", "item": "ingot_iron", "count": 4},
                     {"type": "xp", "amount": 12}]},
        {"id": "h:a2", "chapter": "h:a", "title": "二",
         "tasks": [{"type": "check"}],
         "rewards": [{"type": "item", "item": "ingot_copper", "count": 6},
                     {"type": "coins", "amount": 9}]},
        {"id": "h:a3", "chapter": "h:a", "title": "三",
         "tasks": [{"type": "check"}],
         "rewards": [{"type": "choice", "options": [{"item": "coal"}, {"item": "charcoal"}]}]},
        {"id": "h:gate", "chapter": "h:a", "title": "卡关",
         "requires": ["h:a1", "h:a2", "h:a3"], "need": 2,
         "tasks": [
           {"type": "have", "item": ["plate_iron", "plate_steel"], "count": 4},
           {"type": "signal", "key": "made_fluid:sulfur_dioxide/oxygen", "count": 1000},
           {"type": "visit", "dimension": "h:far", "at": [100000000000, -42], "radius": 8}
         ]}
      ]
    }"#;
    let (book, problems) = Book::build([&Layer::from_json(text).unwrap()]);
    assert!(problems.is_empty(), "{problems:?}");
    book
}

#[test]
fn claim_batch_summary_reports_claimed_deferred_and_choice() {
    let book = sample_book();
    let mut p = Progress::default();
    for id in ["h:a1", "h:a2", "h:a3"] {
        assert!(p.check(book.quest(id).unwrap(), 10));
    }

    let mut slots_left = 1usize;
    let batch = p.claim_batch(&book, 7, ClaimScope::Chapter("h:a"), |items| {
        if slots_left >= items.len() {
            slots_left -= items.len();
            true
        } else {
            false
        }
    });
    let summary = batch.summary();
    assert_eq!(summary.claimed_count, 1);
    assert_eq!(summary.deferred_count, 1);
    assert_eq!(summary.skipped_choice_count, 1);
    assert_eq!(summary.xp, 12);
    assert_eq!(summary.coins, 0);
    assert_eq!(summary.item_stacks, 1);
    assert_eq!(summary.item_total, 4);
    assert!(summary.has_remaining());
    assert!(!summary.is_clean());

    let second = p.claim_batch(&book, 7, ClaimScope::All, |_| true);
    let second_summary = second.summary();
    assert_eq!(second_summary.claimed_count, 1);
    assert_eq!(second_summary.deferred_count, 0);
    assert_eq!(second_summary.skipped_choice_count, 1);
    assert_eq!(second_summary.coins, 9);
    assert_eq!(second_summary.item_total, 6);
    assert!(second_summary.has_remaining());
}

#[test]
fn quest_hint_covers_locked_open_claimable_and_claimed_states() {
    let book = sample_book();
    let mut p = Progress::default();

    assert!(build_quest_hint(&book, &p, "h:missing", 7, true).is_none());

    // 锁定状态：缺少 3 个前置，但 need=2，因此还需完成 2 个。
    let locked = build_quest_hint(&book, &p, "h:gate", 7, true).unwrap();
    assert_eq!(locked.stage, HintStage::Locked);
    assert!(locked.blocked);
    assert_eq!(
        locked.reasons[0],
        BlockerReason::MissingRequires {
            ids: vec!["h:a1".into(), "h:a2".into(), "h:a3".into()],
            needed: 2,
        }
    );
    assert!(locked.jumps.iter().all(|j| j.prefer_calc));
    assert_eq!(locked.jumps.len(), 4);

    // 完成 a1 与 a2 后解锁 gate，推进部分流体产量。
    assert!(p.check(book.quest("h:a1").unwrap(), 20));
    assert!(p.check(book.quest("h:a2").unwrap(), 21));
    assert!(p.check(book.quest("h:a3").unwrap(), 22));
    p.record(
        &book,
        Event::Signal("made_fluid:sulfur_dioxide/oxygen", 400),
        25,
    );

    let open = build_quest_hint(&book, &p, "h:gate", 7, false).unwrap();
    assert_eq!(open.stage, HintStage::Open);
    assert!(!open.blocked);
    assert!(open.jumps.iter().all(|j| !j.prefer_calc));
    assert!(open.reasons.iter().any(|r| matches!(
        r,
        BlockerReason::IncompleteTask {
            task_key,
            current: 400,
            target: 1000,
            remaining: 600,
        } if task_key == "signal made_fluid:sulfur_dioxide/oxygen"
    )));
    assert!(open.jumps.iter().any(|j| {
        j.amount == 600
            && matches!(
                &j.target,
                CalcTargetKind::Fluid { key } if key == "sulfur_dioxide"
            )
    }));

    // 普通可领与多选一可领。
    let claimable = build_quest_hint(&book, &p, "h:a1", 7, false).unwrap();
    assert_eq!(claimable.stage, HintStage::Done);
    assert_eq!(
        claimable.reasons,
        vec![BlockerReason::ReadyToClaim { has_choice: false }]
    );

    let choice_claimable = build_quest_hint(&book, &p, "h:a3", 7, false).unwrap();
    assert_eq!(
        choice_claimable.reasons,
        vec![BlockerReason::ReadyToClaim { has_choice: true }]
    );

    // 领奖后变为已领取状态。
    p.claim(book.quest("h:a1").unwrap(), 7, &[]).unwrap();
    let claimed = build_quest_hint(&book, &p, "h:a1", 7, false).unwrap();
    assert_eq!(claimed.reasons, vec![BlockerReason::AlreadyClaimed]);
}

#[test]
fn hint_and_jump_codec_round_trip_with_64bit_coord_and_rejects_bad_frames() {
    let book = sample_book();
    let p = Progress::default();
    let hint = build_quest_hint(&book, &p, "h:gate", 7, true).unwrap();
    let encoded = hint.encode_bytes().unwrap();
    let decoded = QuestHint::decode_bytes(&encoded).unwrap();
    assert_eq!(decoded, hint);

    let far_x: Coord = 100_000_000_000;
    let far_z: Coord = -42;
    let req = CalcJumpRequest::from_target(
        "h:gate",
        "visit h:far 100000000000 -42",
        1,
        &JumpTarget::Dimension {
            dimension: "h:far".into(),
            at: Some([far_x, far_z]),
            radius: 8,
        },
        true,
    );
    let req_bytes = req.encode_bytes().unwrap();
    let req_decoded = CalcJumpRequest::decode_bytes(&req_bytes).unwrap();
    assert_eq!(req_decoded, req);

    // 拒绝空字节、坏魔数、坏版本与超限长度。
    assert!(QuestHint::decode_bytes(&[]).is_err());
    assert!(CalcJumpRequest::decode_bytes(&[]).is_err());

    let mut bad_magic = encoded.clone();
    bad_magic[0] = b'X';
    assert!(QuestHint::decode_bytes(&bad_magic).is_err());

    let mut bad_ver = req_bytes.clone();
    bad_ver[4..8].copy_from_slice(&2u32.to_le_bytes());
    assert!(CalcJumpRequest::decode_bytes(&bad_ver).is_err());

    let oversized = vec![0u8; MAX_HINT_BYTES + 1];
    assert!(QuestHint::decode_bytes(&oversized).is_err());
    assert!(CalcJumpRequest::decode_bytes(&oversized).is_err());
}
