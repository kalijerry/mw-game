//! 默认与自定义的叠加：能加、能改、能删、能整套换掉，写错不致命。

use mw_quest::{Book, Layer};

const BASE: &str = r#"{
  "chapters": [{"id": "base:start", "title": {"zh": "起步", "en": "Start"}}],
  "quests": [
    {"id": "base:wood", "chapter": "base:start", "title": "木头",
     "tasks": [{"type": "have", "item": ["base:oak_log", "base:birch_log"], "count": 4}]},
    {"id": "base:bench", "chapter": "base:start", "title": "工作台", "requires": ["base:wood"],
     "tasks": [{"type": "craft", "item": "base:workbench"}],
     "rewards": [{"type": "xp", "amount": 5}]}
  ]
}"#;

fn layer(text: &str) -> Layer {
    Layer::from_json(text).unwrap()
}

fn ids(book: &Book) -> Vec<&str> {
    book.quests().map(|q| q.id.as_str()).collect()
}

#[test]
fn defaults_can_be_changed_deleted_or_dropped() {
    let base = layer(BASE);
    let (book, problems) = Book::build([&base]);
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(ids(&book), ["base:bench", "base:wood"]);
    assert_eq!(book.chapters()[0].title.get("en"), "Start");

    let mut world = Layer::default();
    world.delete("base:wood");
    let (book, problems) = Book::build([&base, &world]);
    assert_eq!(ids(&book), ["base:bench"]);
    assert!(book.quest("base:bench").unwrap().requires.is_empty());
    assert_eq!(problems.len(), 1, "提示前置没了");

    world.restore("base:wood");
    assert_eq!(Book::build([&base, &world]).0, Book::build([&base]).0);

    world.delete("base:start");
    assert!(ids(&Book::build([&base, &world]).0).is_empty());

    let own = layer(
        r#"{"drop_defaults": true,
            "chapters": [{"id": "my:a", "title": "自定义"}],
            "quests": [{"id": "my:q", "chapter": "my:a", "title": "一", "tasks": [{"type": "check"}]}]}"#,
    );
    let (book, problems) = Book::build([&base, &own]);
    assert!(problems.is_empty());
    assert_eq!(ids(&book), ["my:q"]);
    assert_eq!(layer(&own.to_json()), own, "导出能读回");
}

#[test]
fn mistakes_are_reported_and_worked_around() {
    let base = layer(BASE);
    let bad = layer(
        r#"{"quests": [
          {"id": "base:wood", "chapter": "base:start", "title": "木头", "requires": ["base:bench"],
           "tasks": [{"type": "check"}]},
          {"id": "base:after", "chapter": "base:start", "title": "后续", "requires": ["base:bench"],
           "tasks": [{"type": "check"}]},
          {"id": "nocolon", "chapter": "base:start", "title": "x", "tasks": [{"type": "check"}]},
          {"id": "base:empty", "chapter": "base:start", "title": "x", "tasks": []},
          {"id": "base:lost", "chapter": "base:none", "title": "x", "tasks": [{"type": "check"}]}
        ]}"#,
    );
    let (book, problems) = Book::build([&base, &bad]);
    assert_eq!(ids(&book), ["base:after", "base:bench", "base:wood"]);
    assert_eq!(problems.len(), 4, "{problems:?}");
    let cleared = ["base:bench", "base:wood"]
        .iter()
        .filter(|id| book.quest(id).unwrap().requires.is_empty())
        .count();
    assert_eq!(cleared, 1, "环只断一处");
    assert_eq!(book.quest("base:after").unwrap().requires, ["base:bench"]);
    assert!(Layer::from_json(r#"{"quest": []}"#).is_err());
}

#[test]
fn the_merged_book_survives_the_trip_to_the_window() {
    let (book, _) = Book::build([&layer(BASE)]);
    let sent = book.to_layer().to_json();
    let (seen, problems) = Book::build([&layer(&sent)]);
    assert!(problems.is_empty());
    assert_eq!(seen, book);
}
