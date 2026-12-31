//! 跨模块集成测试：一键领奖汇总、卡关原因诊断、直跳算料请求构造与编解码边界。

use mw_coord::Coord;
use mw_quest::{
    build_quest_hint, diagnose_quest, BlockerReason, Book, CalcJumpRequest, CalcTargetKind,
    ClaimScope, ClaimSummary, Event, HintStage, JumpTarget, Layer, Progress, QuestHint,
    MAX_HINT_BYTES,
};

fn build_book(layers: [&str; 2]) -> Book {
    let parsed: Vec<Layer> = layers
        .iter()
        .map(|s| Layer::from_json(s).unwrap())
        .collect();
    let (book, problems) = Book::build([&parsed[0], &parsed[1]]);
    assert!(problems.is_empty(), "{problems:?}");
    book
}

const ALPHA: &str = r#"{"chapters":[{"id":"w:alpha","title":"甲章","order":1}],"quests":[
{"id":"w:a1","chapter":"w:alpha","title":"铁锭准备","tasks":[{"type":"check"}],"rewards":[{"type":"item","item":"ingot_iron","count":4},{"type":"xp","amount":15}]},
{"id":"w:a2","chapter":"w:alpha","title":"双份补给","tasks":[{"type":"check"}],"rewards":[{"type":"item","item":"ingot_iron","count":3},{"type":"item","item":"ingot_copper","count":5},{"type":"coins","amount":12}]},
{"id":"w:a3","chapter":"w:alpha","title":"自选奖励","tasks":[{"type":"check"}],"rewards":[{"type":"choice","options":[{"item":"coal"},{"item":"charcoal"}]}]}]}"#;

const BETA: &str = r#"{"chapters":[{"id":"w:beta","title":"乙章","order":2}],"quests":[
{"id":"w:b1","chapter":"w:beta","title":"纯工分任务","tasks":[{"type":"check"}],"rewards":[{"type":"xp","amount":20},{"type":"coins","amount":8}]},
{"id":"w:gate","chapter":"w:beta","title":"综合门槛","requires":["w:a1","w:a2","w:a3"],"need":2,"tasks":[
{"type":"have","item":["plate_iron","plate_steel"],"count":6},
{"type":"signal","key":"made_fluid:coolant_mix/water","count":1000},
{"type":"signal","key":"made:gear_alloy/ingot","count":5},
{"type":"place","block":"kiln_core","count":2},
{"type":"kill","mob":"stone_crawler","count":3},
{"type":"visit","dimension":"w:outer","at":[500000000000,-123456789012],"radius":16},
{"type":"signal","key":"structure:formed/kiln","count":1},
{"type":"check"}]}]}"#;

#[test]
fn claim_summary_empty_merge_idempotent_and_order_independent() {
    let book_ab = build_book([ALPHA, BETA]);
    let book_ba = build_book([BETA, ALPHA]);

    // 空列表：无可领任务时汇总为零且干净。
    let mut empty = Progress::default();
    let empty_s = empty
        .claim_batch(&book_ab, 1, ClaimScope::All, |_| true)
        .summary();
    assert_eq!(empty_s, ClaimSummary::default());
    assert!(empty_s.is_clean() && !empty_s.has_remaining());

    // 正反层序构建的书，批量领奖汇总完全一致。
    let (mut p_ab, mut p_ba) = (Progress::default(), Progress::default());
    for id in ["w:a1", "w:a2", "w:a3", "w:b1"] {
        assert!(p_ab.check(book_ab.quest(id).unwrap(), 10));
        assert!(p_ba.check(book_ba.quest(id).unwrap(), 10));
    }
    let s_ab = p_ab
        .claim_batch(&book_ab, 9, ClaimScope::All, |_| true)
        .summary();
    let s_ba = p_ba
        .claim_batch(&book_ba, 9, ClaimScope::All, |_| true)
        .summary();
    assert_eq!(s_ab, s_ba);
    assert_eq!(s_ab.claimed_count, 3);
    assert_eq!(s_ab.deferred_count, 0);
    assert_eq!(s_ab.skipped_choice_count, 1);
    assert_eq!(s_ab.xp, 35);
    assert_eq!(s_ab.coins, 20);
    assert_eq!(s_ab.item_stacks, 3);
    assert_eq!(s_ab.item_total, 12);
    assert!(s_ab.has_remaining() && !s_ab.is_clean());

    // 重复领奖幂等：再次执行不会重复发放。
    let repeat = p_ab
        .claim_batch(&book_ab, 9, ClaimScope::All, |_| true)
        .summary();
    assert_eq!(repeat.claimed_count, 0);
    assert_eq!(repeat.skipped_choice_count, 1);
    assert_eq!((repeat.xp, repeat.coins, repeat.item_total), (0, 0, 0));

    // 合并另一份同任务已完成但未领的进度，已领记录保留，不会二次发奖。
    let mut dup = Progress::default();
    assert!(dup.check(book_ab.quest("w:a1").unwrap(), 11));
    assert!(dup.check(book_ab.quest("w:b1").unwrap(), 12));
    p_ab.merge(&dup);
    let after = p_ab
        .claim_batch(&book_ab, 9, ClaimScope::Chapter("w:beta"), |_| true)
        .summary();
    assert_eq!(after, ClaimSummary::default());
    assert!(after.is_clean());
}

#[test]
fn claim_summary_tracks_deferred_and_cleanliness() {
    let book = build_book([ALPHA, BETA]);
    let mut p = Progress::default();
    assert!(p.check(book.quest("w:a1").unwrap(), 1));
    assert!(p.check(book.quest("w:a2").unwrap(), 2));

    let full = p
        .claim_batch(&book, 3, ClaimScope::Chapter("w:alpha"), |_| false)
        .summary();
    assert_eq!((full.claimed_count, full.deferred_count), (0, 2));
    assert!(full.has_remaining() && !full.is_clean());

    let done = p
        .claim_batch(&book, 3, ClaimScope::Chapter("w:alpha"), |_| true)
        .summary();
    assert_eq!(done.claimed_count, 2);
    assert_eq!(done.item_total, 12);
    assert!(done.is_clean() && !done.has_remaining());
}

#[test]
fn diagnose_and_jump_requests_cover_all_target_kinds_and_gaps() {
    let book = build_book([ALPHA, BETA]);
    let mut p = Progress::default();
    assert!(diagnose_quest(&book, &p, "w:missing").is_none());
    assert!(build_quest_hint(&book, &p, "w:missing", 5, true).is_none());

    // 锁定阶段：缺 3 个前置，need=2；Keys::Any 展开 2 项，Check 为 0 项，共 8 条。
    let locked = build_quest_hint(&book, &p, "w:gate", 5, true).unwrap();
    assert_eq!(locked.stage, HintStage::Locked);
    assert!(locked.blocked);
    assert_eq!(
        locked.reasons[0],
        BlockerReason::MissingRequires {
            ids: vec!["w:a1".into(), "w:a2".into(), "w:a3".into()],
            needed: 2,
        }
    );
    assert_eq!(locked.jumps.len(), 8);
    assert!(locked.jumps.iter().all(|j| j.prefer_calc));

    // 解锁并推进部分进度，验证 remaining 与 CalcTargetKind 映射。
    assert!(p.check(book.quest("w:a1").unwrap(), 10));
    assert!(p.check(book.quest("w:a2").unwrap(), 11));
    p.record(
        &book,
        Event::Signal("made_fluid:coolant_mix/water", 350),
        12,
    );
    p.record(&book, Event::Signal("made:gear_alloy/ingot", 2), 13);
    p.record(&book, Event::Placed("kiln_core"), 14);
    p.record(&book, Event::Killed("stone_crawler"), 15);
    p.record(&book, Event::Signal("structure:formed/kiln", 1), 16);

    let diag = diagnose_quest(&book, &p, "w:gate").unwrap();
    assert!(!diag.is_blocked());
    let jumps = diag.jump_requests(false);
    assert_eq!(jumps.len(), 7);
    assert!(jumps.iter().all(|j| !j.prefer_calc));

    let far_x: Coord = 500_000_000_000;
    let far_z: Coord = -123_456_789_012;
    let has = |amt: u32, t: CalcTargetKind| jumps.iter().any(|j| j.amount == amt && j.target == t);
    assert!(has(
        650,
        CalcTargetKind::Fluid {
            key: "coolant_mix".into()
        }
    ));
    assert!(has(
        3,
        CalcTargetKind::Item {
            key: "gear_alloy".into()
        }
    ));
    assert!(has(
        1,
        CalcTargetKind::Block {
            key: "kiln_core".into()
        }
    ));
    assert!(has(
        2,
        CalcTargetKind::Mob {
            key: "stone_crawler".into()
        }
    ));
    assert!(has(
        1,
        CalcTargetKind::Dimension {
            dimension: "w:outer".into(),
            at: Some([far_x, far_z]),
            radius: 16,
        }
    ));
    assert!(!jumps
        .iter()
        .any(|j| matches!(&j.target, CalcTargetKind::Signal { .. })));

    let ready = build_quest_hint(&book, &p, "w:a1", 5, false).unwrap();
    assert_eq!(ready.stage, HintStage::Done);
    assert_eq!(
        ready.reasons,
        vec![BlockerReason::ReadyToClaim { has_choice: false }]
    );
    p.claim(book.quest("w:a1").unwrap(), 5, &[]).unwrap();
    let claimed = build_quest_hint(&book, &p, "w:a1", 5, false).unwrap();
    assert_eq!(claimed.reasons, vec![BlockerReason::AlreadyClaimed]);
}

#[test]
fn hint_codec_round_trip_and_strict_rejections() {
    let book = build_book([ALPHA, BETA]);
    let hint = build_quest_hint(&book, &Progress::default(), "w:gate", 5, true).unwrap();
    let encoded = hint.encode_bytes().unwrap();
    assert_eq!(QuestHint::decode_bytes(&encoded).unwrap(), hint);
    assert_eq!(hint.encode_bytes().unwrap(), encoded);

    let targets = [
        JumpTarget::Item("ingot_iron".into()),
        JumpTarget::Fluid("coolant_mix".into()),
        JumpTarget::Block("kiln_core".into()),
        JumpTarget::Mob("stone_crawler".into()),
        JumpTarget::Dimension {
            dimension: "w:outer".into(),
            at: None,
            radius: 4,
        },
        JumpTarget::Signal("structure:formed/kiln".into()),
    ];
    for (idx, target) in targets.iter().enumerate() {
        let req = CalcJumpRequest::from_target("w:gate", "t", idx as u32 + 1, target, idx % 2 == 0);
        let bytes = req.encode_bytes().unwrap();
        assert_eq!(CalcJumpRequest::decode_bytes(&bytes).unwrap(), req);
        assert!(QuestHint::decode_bytes(&bytes).is_err());
    }
    assert!(CalcJumpRequest::decode_bytes(&encoded).is_err());

    // 空字节、截断头与截断载荷。
    for bad in [
        &b""[..],
        &encoded[..3],
        &encoded[..7],
        &encoded[..8],
        &encoded[..encoded.len() - 1],
    ] {
        assert!(QuestHint::decode_bytes(bad).is_err());
    }
    // 版本错误（0、2、MAX）与尾随字节。
    for bad_ver in [0u32, 2u32, u32::MAX] {
        let mut frame = encoded.clone();
        frame[4..8].copy_from_slice(&bad_ver.to_le_bytes());
        assert!(QuestHint::decode_bytes(&frame).is_err());
    }
    let mut trailing = encoded.clone();
    trailing.extend_from_slice(b"junk");
    assert!(QuestHint::decode_bytes(&trailing).is_err());

    // 非法枚举变体与坐标类型错误。
    let mut bad_tag = encoded[..8].to_vec();
    bad_tag.extend_from_slice(
        br#"{"quest_id":"x","stage":"bogus","blocked":false,"reasons":[],"jumps":[]}"#,
    );
    assert!(QuestHint::decode_bytes(&bad_tag).is_err());

    let mut bad_coord = encoded[..8].to_vec();
    bad_coord[..4].copy_from_slice(b"MWCJ");
    bad_coord.extend_from_slice(
        br#"{"quest_id":"x","task_key":"v","amount":1,"prefer_calc":true,"target":{"kind":"dimension","dimension":"d","at":["bad",0],"radius":1}}"#,
    );
    assert!(CalcJumpRequest::decode_bytes(&bad_coord).is_err());

    // 编码与解码字节上限。
    let huge = CalcJumpRequest::from_target(
        "w:gate",
        "k".repeat(MAX_HINT_BYTES),
        1,
        &JumpTarget::Signal("s".into()),
        false,
    );
    assert!(huge.encode_bytes().is_err());
    assert!(QuestHint::decode_bytes(&vec![0u8; MAX_HINT_BYTES + 1]).is_err());
    assert!(CalcJumpRequest::decode_bytes(&vec![0u8; MAX_HINT_BYTES + 1]).is_err());
}
