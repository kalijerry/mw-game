//! 进度：解锁、各种条件、团队共享与个人领奖、可重复任务、存读档。

use mw_coord::Coord;
use mw_quest::{Book, ClaimError, Event, Layer, Progress, QuestState, Reward};

fn book() -> Book {
    let text = r#"{
      "chapters": [{"id": "t:c", "title": "c"}],
      "quests": [
        {"id": "t:hold", "chapter": "t:c", "title": "持有",
         "tasks": [{"type": "have", "item": ["a", "b"], "count": 3}]},
        {"id": "t:make", "chapter": "t:c", "title": "合成", "requires": ["t:hold"],
         "tasks": [{"type": "craft", "item": "a", "count": 2}, {"type": "place", "block": "m"}],
         "rewards": [{"type": "coins", "amount": 1},
                     {"type": "choice", "options": [{"item": "x"}, {"item": "y", "count": 2}]}]},
        {"id": "t:give", "chapter": "t:c", "title": "交付", "requires": ["t:make", "t:hold"],
         "need": 1, "repeat_ms": 1000,
         "tasks": [{"type": "submit", "item": ["a", "b"], "count": 5}],
         "rewards": [{"type": "xp", "amount": 2}]},
        {"id": "t:go", "chapter": "t:c", "title": "抵达",
         "tasks": [{"type": "visit", "dimension": "far", "at": [100000000000, -5], "radius": 3},
                   {"type": "check"}]}
      ]
    }"#;
    let (book, problems) = Book::build([&Layer::from_json(text).unwrap()]);
    assert!(problems.is_empty(), "{problems:?}");
    book
}

#[test]
fn counting_waits_for_unlock_and_rewards_are_per_player() {
    let book = book();
    let make = book.quest("t:make").unwrap();
    let mut p = Progress::default();
    assert_eq!(p.state(make), QuestState::Locked);
    assert!(p.record(&book, Event::Crafted("a", 9), 0).is_empty());
    assert_eq!(p.count(make, &make.tasks[0]), 0, "没解锁不累计");

    assert_eq!(
        p.observe_held(&book, |k| u32::from(k == "a") * 2, 0),
        [""; 0]
    );
    assert_eq!(p.observe_held(&book, |_| 2, 0), ["t:hold"]);
    assert_eq!(p.state(make), QuestState::Open);

    assert!(p.record(&book, Event::Crafted("a", 9), 1).is_empty());
    assert_eq!(p.claim(make, 1, &[0]), Err(ClaimError::NotDone));
    assert_eq!(p.record(&book, Event::Placed("m"), 2), ["t:make"]);

    assert_eq!(p.claim(make, 1, &[]), Err(ClaimError::BadChoice));
    assert!(p.claimable(make, 1), "选错不算领过");
    let got = p.claim(make, 1, &[1]).unwrap();
    assert_eq!(
        got[1],
        Reward::Item {
            item: "y".into(),
            count: 2
        }
    );
    assert_eq!(p.claim(make, 1, &[1]), Err(ClaimError::Claimed));
    assert!(p.claim(make, 2, &[0]).is_ok(), "队友另领一份");

    let saved = serde_json::to_string(&p).unwrap();
    assert_eq!(serde_json::from_str::<Progress>(&saved).unwrap(), p);
}

#[test]
fn submit_takes_only_what_is_missing_and_repeats_after_cooldown() {
    let book = book();
    let give = book.quest("t:give").unwrap();
    let mut p = Progress::default();
    assert_eq!(p.submit(give, |_| 9, 0), (vec![], false), "锁着不收");
    p.observe_held(&book, |_| 3, 0);
    let (taken, done) = p.submit(give, |k| if k == "a" { 2 } else { 0 }, 0);
    assert_eq!((taken, done), (vec![("a".into(), 2)], false));
    let (taken, done) = p.submit(give, |_| 10, 100);
    assert_eq!((taken, done), (vec![("a".into(), 3)], true));
    p.refresh(&book, 1099);
    assert_eq!(p.state(give), QuestState::Done);
    p.refresh(&book, 1100);
    assert_eq!(p.state(give), QuestState::Open);
    assert_eq!(p.count(give, &give.tasks[0]), 0);
    assert!(p.claimable(give, 7), "上一轮的奖励还在");
}

#[test]
fn far_positions_and_checkboxes() {
    let book = book();
    let go = book.quest("t:go").unwrap();
    let mut p = Progress::default();
    let x: Coord = 100_000_000_004;
    p.record(&book, Event::At("far", [x, -5]), 0);
    assert_eq!(p.count(go, &go.tasks[0]), 0, "差四格不算");
    p.record(&book, Event::At("far", [x - 1, -8]), 0);
    assert_eq!(p.count(go, &go.tasks[0]), 1);
    assert!(p.check(go, 0));
}
