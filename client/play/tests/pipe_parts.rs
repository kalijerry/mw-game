//! 管件与抽取驱动件都能在工作台做出来。

#[test]
fn pipe_parts_can_be_crafted() {
    let (items, recipes) = mw_play::default_items().unwrap();
    for key in [
        "pipe_check",
        "pipe_fork",
        "pipe_filter",
        "pipe_limiter",
        "pipe_sorter",
        "pipe_extractor",
        "inline_filter",
        "inline_regulator",
        "inline_splitter",
        "inline_recipe_filter",
        "disposal_bin",
        "disposal_sink",
        "hand_crank",
        "clockwork_box",
        "small_driver",
        "transfer_node",
    ] {
        let id = items.id(key).unwrap_or_else(|| panic!("没有物品 {key}"));
        assert!(!recipes.makers(id).is_empty(), "{key} 没有配方");
    }
}
