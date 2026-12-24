//! 茶叶和可可种得出来，灶台能备成干茶和巧克力。

use mw_items::source::Way;

#[test]
fn tea_and_chocolate_are_obtainable() {
    let (items, recipes) = mw_play::default_items().unwrap();
    let book = mw_play::source_book(&items, &recipes);
    for key in [
        "produce_tea",
        "produce_cocoa",
        "tea_dried",
        "cocoa_powder",
        "chocolate",
    ] {
        assert!(!book.of(key).is_empty(), "{key} 没有来源");
    }
    assert!(book.of("produce_tea").iter().any(|s| s.way == Way::Farm));
}
