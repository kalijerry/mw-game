//! 去外域的控制台在生存里造得出来。

#[test]
fn every_outer_console_is_an_item_with_a_recipe() {
    let (items, recipes) = mw_play::default_items().unwrap();
    for key in [
        "voyage_console_near",
        "voyage_console",
        "voyage_console_deep",
        "voyage_console_reef",
    ] {
        let id = items.id(key).unwrap_or_else(|| panic!("{key} 不是物品"));
        assert!(!recipes.makers(id).is_empty(), "{key} 没有配方");
    }
}
