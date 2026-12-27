//! 团队账本：操作的结果、一键领取、入队合并。

use mw_quest::{Book, Command, Event, Layer, Ledger, Outcome};

fn book() -> Book {
    let text = r#"{
      "chapters": [{"id": "t:c", "title": "c"}],
      "quests": [
        {"id": "t:a", "chapter": "t:c", "title": "a", "tasks": [{"type": "break", "block": "stone"}],
         "rewards": [{"type": "item", "item": "coal", "count": 3}, {"type": "xp", "amount": 4}]},
        {"id": "t:b", "chapter": "t:c", "title": "b", "tasks": [{"type": "submit", "item": "log", "count": 2}],
         "rewards": [{"type": "choice", "options": [{"item": "x"}]}]}
      ]
    }"#;
    Book::build([&Layer::from_json(text).unwrap()]).0
}

#[test]
fn commands_report_what_the_host_must_move() {
    let book = book();
    let mut ledger = Ledger::default();
    ledger.team_mut(1).record(&book, Event::Broke("stone"), 0);
    let give = Command::Submit {
        quest: "t:b".into(),
    };
    let out = ledger
        .team_mut(1)
        .execute(&book, 1, &give, |_| 9, 1)
        .unwrap();
    assert_eq!(out.take, [("log".to_owned(), 2)]);
    let out = ledger
        .team_mut(1)
        .execute(&book, 1, &Command::ClaimAll, |_| 0, 2)
        .unwrap();
    let want = Outcome {
        give: vec![("coal".into(), 3)],
        xp: 4,
        ..Outcome::default()
    };
    assert_eq!(out, want, "多选一的不在一键领取里");
    let missing = Command::Check {
        quest: "t:none".into(),
    };
    assert!(ledger
        .team_mut(1)
        .execute(&book, 1, &missing, |_| 0, 3)
        .is_err());

    assert!(ledger.join(1, 100));
    assert!(!ledger.join(1, 100), "再并一次没有变化");
    let team = ledger.team(100);
    assert!(
        !team.claimable(book.quest("t:a").unwrap(), 1),
        "领过的还是领过"
    );
    assert!(team.claimable(book.quest("t:a").unwrap(), 2));
    let saved = serde_json::to_string(&ledger).unwrap();
    assert_eq!(serde_json::from_str::<Ledger>(&saved).unwrap(), ledger);
}

#[test]
fn completion_is_announced_once_to_each_member_of_that_team_only() {
    let (book, problems) = Book::build(&[Layer::from_json(
        r#"{"chapters":[{"id":"t:c","title":"c"}],"quests":[
            {"id":"t:goal","chapter":"t:c","title":"g","tasks":[{"type":"check"}]}]}"#,
    )
    .unwrap()]);
    assert!(problems.is_empty());
    let mut ledger = Ledger::default();
    assert_eq!(ledger.team_mut(1).announce("t:goal", 10), None);
    ledger.team_mut(1).check(book.quest("t:goal").unwrap(), 500);

    let team = ledger.team_mut(1);
    assert_eq!(team.announce("t:goal", 10), Some(500));
    assert_eq!(team.announce("t:goal", 10), None);
    assert_eq!(team.announce("t:goal", 11), Some(500), "队友各提示一次");
    assert_eq!(
        ledger.team_mut(2).announce("t:goal", 20),
        None,
        "别的队不提示"
    );

    let saved = serde_json::to_string(&ledger).unwrap();
    let mut loaded: Ledger = serde_json::from_str(&saved).unwrap();
    assert_eq!(
        loaded.team_mut(1).announce("t:goal", 10),
        None,
        "读档后不重复"
    );
}
