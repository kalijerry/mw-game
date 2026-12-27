//! 五千个任务、长链和大环：合并、解环、事件和校验都要照常工作。

use mw_quest::{Book, Event, Known, Layer, Progress};

struct All;
impl Known for All {
    fn item(&self, k: &str) -> bool {
        k != "ghost"
    }
    fn obtainable(&self, k: &str) -> bool {
        k != "locked"
    }
    fn handmade(&self, _: &str) -> bool {
        true
    }
    fn mob(&self, _: &str) -> bool {
        true
    }
    fn dimension(&self, _: &str) -> bool {
        true
    }
    fn signal(&self, _: &str) -> bool {
        false
    }
}

fn layer(quests: Vec<String>) -> Layer {
    let text = format!(
        r#"{{"chapters": [{{"id": "t:c", "title": "链", "group": "石器"}}], "quests": [{}]}}"#,
        quests.join(",")
    );
    Layer::from_json(&text).unwrap()
}

fn quest(i: usize, requires: usize, task: &str) -> String {
    format!(
        r#"{{"id": "t:q{i}", "chapter": "t:c", "title": "{i}",
             "requires": ["t:q{requires}"], "tasks": [{task}]}}"#
    )
}

#[test]
fn five_thousand_quests_in_one_chain_closed_into_a_ring() {
    const N: usize = 5000;
    let dig = r#"{"type": "break", "block": "stone"}"#;
    let all = (0..N).map(|i| quest(i, (i + 1) % N, dig)).collect();
    let (book, problems) = Book::build([&layer(all)]);
    assert_eq!(problems.len(), 1, "大环只断一处");
    assert_eq!(book.counts()[0].quests, N);
    assert_eq!(book.counts()[0].group, "石器");

    let mut p = Progress::default();
    let mut done = 0;
    for t in 0..50 {
        done += p.record(&book, Event::Broke("stone"), t).len();
    }
    assert_eq!(done, 50, "一个事件解开一环");
}

#[test]
fn audit_names_missing_and_impossible_things() {
    let task =
        |kind: &str, field: &str, key: &str| format!(r#"{{"type": "{kind}", "{field}": "{key}"}}"#);
    let all = vec![
        quest(0, 0, &task("craft", "item", "ghost")),
        quest(1, 0, &task("have", "item", "locked")),
        quest(2, 0, &task("signal", "key", "nobody")),
        quest(3, 0, &task("break", "block", "locked")),
    ];
    let (book, _) = Book::build([&layer(all)]);
    let found: Vec<_> = book.audit(&All).into_iter().map(|p| p.id).collect();
    assert_eq!(found, ["t:q0", "t:q1", "t:q2"]);
    let table = book.table(&book.chapters()[0], &|k| k.to_uppercase());
    assert!(table.contains("合成 GHOST ×1"), "{table}");
}
