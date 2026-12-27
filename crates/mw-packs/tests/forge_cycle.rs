//! 验证炉温与回收两章的汇合点。

use mw_packs::quests::{default_layers, Book};

#[test]
fn forge_paths_meet_at_the_outer_ring() {
    let (book, issues) = Book::build(&default_layers(|_| true).unwrap());
    assert!(issues.is_empty(), "{issues:?}");
    let chapters = [
        "endgame:beyond_forge_recovery",
        "endgame:beyond_forge_thermal",
    ];
    for problem in book.quality().into_iter().chain(book.clashes()) {
        let quest = book.quest(&problem.id);
        let chapter = quest.map_or(problem.id.as_str(), |q| q.chapter.as_str());
        assert!(!chapters.contains(&chapter), "{problem:?}");
    }
    for (end, feed) in [
        ("sulfur", "valve"),
        ("sulfur", "mill"),
        ("outer", "kit"),
        ("outer", "drive"),
        ("bay", "outer"),
    ] {
        let quest = book.quest(&format!("endgame:cycle_{end}")).unwrap();
        assert!(quest.requires.contains(&format!("endgame:cycle_{feed}")));
    }
}
