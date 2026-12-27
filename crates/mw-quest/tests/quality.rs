//! 质量校验：重复、逐档、文字、奖励和“用起来”的占比各查得出，合格的不误报。

use mw_quest::{Book, Layer};
use serde_json::{json, Value};

fn quest(id: &str, task: Value) -> Value {
    json!({
        "id": format!("base:{id}"), "chapter": "base:one",
        "title": {"zh": format!("任务{id}"), "en": format!("Quest {id}")},
        "desc": {"zh": "说清解决什么问题，接下来通向哪里。", "en": "Why it matters."},
        "tasks": [task],
        "rewards": [{"type": "item", "item": "coal"}]
    })
}

fn book(quests: Vec<Value>) -> Book {
    let layer = json!({
        "chapters": [
            {"id": "base:one", "title": {"zh": "一", "en": "One"}},
            {"id": "base:two", "title": {"zh": "二", "en": "Two"}}
        ],
        "quests": quests
    });
    let layer = Layer::from_json(&layer.to_string()).unwrap();
    let (book, problems) = Book::build([&layer]);
    assert!(problems.is_empty(), "{problems:?}");
    book
}

fn flaws(quests: Vec<Value>) -> Vec<String> {
    let found = book(quests).quality();
    found.into_iter().map(|p| p.id).collect()
}

/// 跨章撞车单独报，不算写任务的人的错。
#[test]
fn clashes_between_chapters_are_reported_apart() {
    let have = |item: String| json!({"type": "have", "item": item});
    let far = |id: &str, item: String| {
        let mut q = quest(id, have(item));
        q["chapter"] = json!("base:two");
        q
    };
    let both = |quests: Vec<Value>| {
        let book = book(quests);
        let ids = |list: Vec<mw_quest::Problem>| list.into_iter().map(|p| p.id).collect::<Vec<_>>();
        (ids(book.quality()), ids(book.clashes()))
    };
    let none: Vec<String> = Vec::new();
    let twins = vec![quest("a", have("gear".into())), far("b", "gear".into())];
    assert_eq!(both(twins), (none.clone(), vec!["base:b".to_owned()]));
    let tier = |n: u32| format!("press_t{n}");
    let ladder = vec![
        quest("a", have(tier(1))),
        quest("b", have(tier(2))),
        far("c", tier(3)),
    ];
    assert_eq!(both(ladder), (none, vec!["base:c".to_owned()]));
}

#[test]
fn having_and_crafting_the_same_thing_is_a_repeat() {
    let have = |n: u32| json!({"type": "have", "item": "gear", "count": n});
    let craft = json!({"type": "craft", "item": "gear"});
    let place = json!({"type": "place", "block": "gear"});
    let found = flaws(vec![quest("a", have(1)), quest("b", craft)]);
    assert_eq!(found, ["base:b"]);
    assert!(flaws(vec![quest("a", have(1)), quest("b", place)]).is_empty());
    assert!(flaws(vec![quest("a", have(1)), quest("b", have(64))]).is_empty());
    let mut supply = quest("b", have(1));
    supply["repeat_ms"] = json!(60_000);
    assert!(flaws(vec![quest("a", have(1)), supply]).is_empty());
}

#[test]
fn a_tier_ladder_keeps_two_steps() {
    let tier = |n: u32| {
        let task = json!({"type": "have", "item": format!("press_t{n}")});
        quest(&n.to_string(), task)
    };
    assert_eq!(flaws(vec![tier(1), tier(2), tier(3)]), ["base:3"]);
}

#[test]
fn raw_keys_and_thin_descriptions_are_reported() {
    let task = |k: &str| json!({"type": "have", "item": k});
    let mut raw = quest("a", task("a"));
    raw["title"] = json!({"zh": "tank_t2", "en": "tank_t2"});
    let mut thin = quest("b", task("b"));
    thin["desc"] = json!({"zh": "做一个。", "en": "Make one."});
    let mut zh_only = quest("c", task("c"));
    zh_only["title"] = json!("只有中文");
    assert_eq!(
        flaws(vec![raw, thin, zh_only]),
        ["base:a", "base:b", "base:c"]
    );
}

#[test]
fn chapters_need_item_rewards_and_quests_that_use_things() {
    let list = |used: usize, paid: usize| {
        let one = |i: usize| {
            let kind = if i < used { "place" } else { "have" };
            let field = if i < used { "block" } else { "item" };
            let task = json!({"type": kind, field: format!("thing{i}")});
            let mut q = quest(&i.to_string(), task);
            if i >= paid {
                q["rewards"] = json!([{"type": "xp", "amount": 5}]);
            }
            q
        };
        (0..8).map(one).collect::<Vec<_>>()
    };
    assert!(flaws(list(2, 4)).is_empty());
    assert_eq!(flaws(list(1, 4)), ["base:one"]);
    assert_eq!(flaws(list(2, 3)), ["base:one"]);
    // 供货最多顶一半：只有供货不够，搭上一条放置才够。
    let with_supply = |used: usize| {
        let mut quests = list(used, 4);
        quests[6]["repeat_ms"] = json!(60_000);
        quests[7]["repeat_ms"] = json!(60_000);
        flaws(quests)
    };
    assert_eq!(with_supply(0), ["base:one"]);
    assert!(with_supply(1).is_empty());
}
