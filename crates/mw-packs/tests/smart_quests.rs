//! 智能时代的交货路径：从旧章节接入，不要求先做可选供货，返修放行后才能常供。

use mw_packs::quests::{default_layers, Book};
use std::collections::BTreeSet;

#[test]
fn assembly_contracts_require_both_production_and_rework() {
    let layers = default_layers(|_| true).unwrap();
    let (book, issues) = Book::build(&layers);
    assert!(issues.is_empty(), "{issues:?}");
    let chapters = ["machine:smart_tungsten", "machine:smart_assembly"];
    let own = |id: &str| {
        chapters.contains(&id)
            || book
                .quest(id)
                .is_some_and(|q| chapters.contains(&q.chapter.as_str()))
    };
    for issue in book.quality() {
        assert!(!own(&issue.id), "{issue:?}");
    }

    let mut pending = vec!["machine:bench_supply"];
    let mut needed = BTreeSet::new();
    while let Some(id) = pending.pop() {
        if !needed.insert(id) {
            continue;
        }
        let quest = book.quest(id).unwrap();
        if own(id) && id != "machine:bench_supply" {
            assert!(!quest.optional, "{id}");
        }
        pending.extend(quest.requires.iter().map(String::as_str));
    }
    for id in [
        "machine:tungsten_concentrate",
        "machine:w_apt",
        "machine:w_filament",
        "machine:bench_electrics",
        "machine:bench_mechanics",
        "machine:bench_clean",
        "machine:bench_ship",
        "machine:bench_recheck",
    ] {
        assert!(needed.contains(id), "{id}");
    }
}
