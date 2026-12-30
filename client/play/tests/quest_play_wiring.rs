//! 任务书、地点/路线目标、来源查询在 `mw-play` 层的接线集成测试：
//! 覆盖默认层与版本层装配、放置方块/来源表查询接线、非法编号/缺前置/重复领取拒收、
//! 卡关提示编解码校验、团队账本增量同步与步长无关确定性，以及远坐标 64 位 `Coord` 精度。

use std::collections::BTreeSet;

use mw_play::quests::{
    build_quest_hint, default_layers, diagnose_quest, Book, CalcTargetKind, ClaimError, Command,
    Event, HintStage, Layer, Ledger, Progress, QuestHint, QuestState, Task,
};
use mw_play::{default_blocks, Edition};
use mw_world::{coord, BlockId, BlockRegistry, Coord};

const FAR_X: Coord = coord(1_000_000_003);
const FAR_Z: Coord = coord(-1_000_000_005);
const HIGH_SHIFT: Coord = 4_294_967_296;

fn sample_book() -> Book {
    let json = format!(
        r#"{{"chapters":[{{"id":"test:wiring","title":"接线测试"}}],"quests":[
{{"id":"test:root","chapter":"test:wiring","title":"起点","tasks":[{{"type":"check"}}],"rewards":[{{"type":"choice","options":[{{"item":"iron_ingot","count":2}},{{"item":"copper_ingot","count":4}}]}},{{"type":"xp","amount":15}}]}},
{{"id":"test:child","chapter":"test:wiring","title":"交付","requires":["test:root"],"tasks":[{{"type":"submit","item":"iron_ingot","count":2}}],"rewards":[{{"type":"item","item":"plank","count":8}}]}},
{{"id":"test:repeat","chapter":"test:wiring","title":"循环","repeat_ms":5000,"tasks":[{{"type":"craft","item":"plank","count":2}}],"rewards":[{{"type":"coins","amount":5}}]}},
{{"id":"test:far","chapter":"test:wiring","title":"远地","tasks":[{{"type":"visit","dimension":"base:overworld","at":[{FAR_X},{FAR_Z}],"radius":8}},{{"type":"signal","key":"made:iron_ingot/iron_ore","count":1}}]}},
{{"id":"test:far_next","chapter":"test:wiring","title":"复核","requires":["test:far"],"tasks":[{{"type":"visit","dimension":"base:overworld","at":[{FAR_X},{FAR_Z}],"radius":8}}]}}
]}}"#
    );
    let layer = Layer::from_json(&json).expect("测试章节 JSON 合法");
    let (book, problems) = Book::build([&layer]);
    assert!(problems.is_empty(), "{problems:#?}");
    book
}

fn claim(quest: &str, picks: Vec<usize>) -> Command {
    Command::Claim {
        quest: quest.into(),
        picks,
    }
}

#[test]
fn default_and_edition_quest_layers_wire_to_blocks() {
    let layers = default_layers(|_| true).expect("默认章节可读");
    let (book, problems) = Book::build(&layers);
    assert!(problems.is_empty(), "{problems:#?}");

    let blocks = default_blocks().expect("默认方块注册表");
    let names: Vec<&str> = (1..blocks.len() as u32)
        .filter_map(|id| Some(blocks.def(BlockId(id))?.name.as_str()))
        .collect();
    let mut missing = Vec::new();
    for quest in book.quests() {
        for task in &quest.tasks {
            if let Task::Place { block, .. } = task {
                for key in block.all() {
                    let prefix = format!("base:{key}");
                    if !names.iter().any(|n| n.starts_with(&prefix)) {
                        missing.push(format!("{} -> {key}", quest.id));
                    }
                }
            }
        }
    }
    assert!(missing.is_empty(), "放置任务缺方块：{missing:#?}");

    for edition in [Edition::Light, Edition::Sky] {
        let mut combined = default_layers(|_| true).expect("默认章节");
        let mut seen = BTreeSet::new();
        for layer in &combined {
            for q in &layer.quests {
                assert!(seen.insert(q.id.clone()), "默认任务标识重复：{}", q.id);
            }
        }
        for text in edition.quest_layers() {
            let extra = Layer::from_json(text).expect("版本章节");
            for q in &extra.quests {
                assert!(seen.insert(q.id.clone()), "版本任务标识重复：{}", q.id);
            }
            combined.push(extra);
        }
        let (_ed_book, ed_problems) = Book::build(&combined);
        assert!(ed_problems.is_empty(), "{edition:?}: {ed_problems:#?}");
    }
}

#[test]
fn rejects_unknown_quest_locked_prereq_bad_choice_and_duplicate_claim() {
    let book = sample_book();
    let mut progress = Progress::default();

    assert!(diagnose_quest(&book, &progress, "test:missing").is_none());
    assert!(build_quest_hint(&book, &progress, "test:missing", 1, true).is_none());
    for cmd in [
        claim("test:missing", vec![]),
        Command::Submit {
            quest: "test:missing".into(),
        },
        Command::Check {
            quest: "test:missing".into(),
        },
    ] {
        assert_eq!(
            progress.execute(&book, 1, &cmd, |_| 0, 100),
            Err(ClaimError::NotDone)
        );
    }

    let child = book.quest("test:child").unwrap();
    let diag = diagnose_quest(&book, &progress, "test:child").unwrap();
    assert!(diag.is_blocked());
    assert_eq!(diag.missing_requires, vec!["test:root"]);
    assert_eq!(diag.requires_needed, 1);
    assert_eq!(progress.submit(child, |_| 99, 100), (vec![], false));
    assert_eq!(
        progress.execute(&book, 1, &claim("test:child", vec![]), |_| 99, 100),
        Err(ClaimError::NotDone)
    );

    let check = Command::Check {
        quest: "test:root".into(),
    };
    progress.execute(&book, 1, &check, |_| 0, 200).unwrap();
    assert_eq!(
        progress.execute(&book, 1, &claim("test:root", vec![]), |_| 0, 210),
        Err(ClaimError::BadChoice)
    );
    assert_eq!(
        progress.execute(&book, 1, &claim("test:root", vec![9]), |_| 0, 220),
        Err(ClaimError::BadChoice)
    );

    let mut skip_choice = progress.clone();
    let all_out = skip_choice
        .execute(&book, 1, &Command::ClaimAll, |_| 0, 225)
        .unwrap();
    assert!(all_out.give.is_empty() && all_out.xp == 0);

    let claimed = progress
        .execute(&book, 1, &claim("test:root", vec![1]), |_| 0, 230)
        .unwrap();
    assert_eq!(claimed.give, vec![("copper_ingot".into(), 4)]);
    assert_eq!(claimed.xp, 15);
    assert_eq!(
        progress.execute(&book, 1, &claim("test:root", vec![1]), |_| 0, 240),
        Err(ClaimError::Claimed)
    );
    let p2 = progress
        .execute(&book, 2, &claim("test:root", vec![0]), |_| 0, 250)
        .unwrap();
    assert_eq!(p2.give, vec![("iron_ingot".into(), 2)]);
}

#[test]
fn quest_hint_codec_roundtrips_far_coords_and_rejects_bad_frames() {
    let book = sample_book();
    let progress = Progress::default();
    let hint = build_quest_hint(&book, &progress, "test:far", 1, true).unwrap();
    assert_eq!(hint.stage, HintStage::Open);
    assert!(hint.jumps.iter().any(|j| matches!(
        &j.target,
        CalcTargetKind::Dimension { dimension, at: Some(pos), radius: 8 }
            if dimension == "base:overworld" && *pos == [FAR_X, FAR_Z]
    )));
    assert!(hint
        .jumps
        .iter()
        .any(|j| matches!(&j.target, CalcTargetKind::Item { key } if key == "iron_ingot")));

    let bytes = hint.encode_bytes().unwrap();
    assert_eq!(QuestHint::decode_bytes(&bytes).unwrap(), hint);
    assert!(QuestHint::decode_bytes(&[]).is_err());
    assert!(QuestHint::decode_bytes(&bytes[..4]).is_err());
    assert!(QuestHint::decode_bytes(&bytes[..bytes.len() - 1]).is_err());
    let mut bad_magic = bytes.clone();
    bad_magic[0] ^= 0xff;
    assert!(QuestHint::decode_bytes(&bad_magic).is_err());
    let mut bad_ver = bytes;
    bad_ver[4] = 99;
    assert!(QuestHint::decode_bytes(&bad_ver).is_err());
}

#[test]
fn progress_sync_merge_and_step_independence() {
    let book = sample_book();
    let repeat = book.quest("test:repeat").unwrap();

    let mut fine = Progress::default();
    for step in 0..20u64 {
        let now = step * 500;
        fine.refresh(&book, now);
        if matches!(now, 1000 | 1500 | 7000 | 7500) {
            fine.record(&book, Event::Crafted("plank", 1), now);
        }
    }
    let mut coarse = Progress::default();
    for now in [0u64, 1500, 6500, 7500, 9500] {
        coarse.refresh(&book, now);
        if matches!(now, 1500 | 7500) {
            coarse.record(&book, Event::Crafted("plank", 2), now);
        }
    }
    assert_eq!(
        (fine.rounds("test:repeat"), coarse.rounds("test:repeat")),
        (2, 2)
    );
    assert_eq!(fine.state(repeat), coarse.state(repeat));
    assert_eq!(fine.done_at("test:repeat"), coarse.done_at("test:repeat"));
    assert_eq!(fine.announce("test:repeat", 1), Some(7500));
    assert_eq!(fine.announce("test:repeat", 1), None);

    let mut replica = Progress::default();
    replica.apply(&fine.changed_from(&replica));
    assert_eq!(replica, fine);
    assert_eq!(fine.changed_from(&replica), Progress::default());

    let mut ledger = Ledger::default();
    ledger
        .team_mut(11)
        .record(&book, Event::Crafted("plank", 2), 1000);
    assert!(ledger.join(11, 99));
    assert!(!ledger.join(11, 99));
    assert_eq!(ledger.team(99).rounds("test:repeat"), 1);
}

#[test]
fn visit_task_keeps_full_64bit_coord_precision_without_same_event_cascade() {
    let book = sample_book();
    let far = book.quest("test:far").unwrap();
    let next = book.quest("test:far_next").unwrap();
    let mut progress = Progress::default();

    progress.record(&book, Event::Signal("made:iron_ingot/iron_ore", 1), 100);
    for (dim, pos) in [
        ("base:overworld", [FAR_X + HIGH_SHIFT, FAR_Z]),
        ("base:overworld", [FAR_X, FAR_Z - HIGH_SHIFT]),
        ("base:nether", [FAR_X, FAR_Z]),
        ("base:overworld", [FAR_X + 9, FAR_Z]),
    ] {
        assert!(progress.record(&book, Event::At(dim, pos), 200).is_empty());
    }
    assert_eq!(progress.state(far), QuestState::Open);
    assert_eq!(progress.state(next), QuestState::Locked);

    let hit = Event::At("base:overworld", [FAR_X + 8, FAR_Z - 8]);
    assert_eq!(progress.record(&book, hit, 300), vec!["test:far"]);
    assert_eq!(progress.state(far), QuestState::Done);
    assert_eq!(progress.state(next), QuestState::Open);
}

#[cfg(feature = "factory")]
#[test]
fn source_book_query_wiring_resolves_real_items_and_rejects_unknown() {
    let (items, recipes) = mw_play::default_items().expect("默认物品与配方表");
    let sources = mw_play::source_book(&items, &recipes);
    assert!(!sources.of("cobble").is_empty());
    assert!(!sources.of("iron_pick").is_empty());
    assert!(!sources.of("dish_bake_wheat").is_empty());
    assert!(sources.of("nonexistent_quest_item").is_empty());
}
