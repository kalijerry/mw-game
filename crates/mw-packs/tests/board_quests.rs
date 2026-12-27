//! 核对板厂和洁净车间的任务书衔接，快洗仍从已有掩模曝光工序接入。

use mw_packs::quests::{default_layers, Book};

#[test]
fn board_and_water_chapters_use_the_live_fab() {
    let (book, issues) = Book::build(&default_layers(|_| true).unwrap());
    assert!(issues.is_empty(), "{issues:?}");
    let chapters = ["machine:info_board", "machine:info_clean"];
    for problem in book.quality() {
        let quest = book.quest(&problem.id);
        let chapter = quest.map_or(problem.id.as_str(), |q| q.chapter.as_str());
        assert!(!chapters.contains(&chapter), "{problem:?}");
    }
    for (end, feed) in [
        ("rinse_start", "exposed"),
        ("rinse_start", "info_water_ro"),
        ("pcb_double", "chips"),
        ("pcb_supply", "pcb_return"),
        ("water_supply", "water_regen"),
    ] {
        let quest = book.quest(&format!("machine:{end}")).unwrap();
        assert!(quest.requires.contains(&format!("machine:{feed}")));
    }
}
