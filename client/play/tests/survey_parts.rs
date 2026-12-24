//! 勘测件和门地址簿在工作台做得出来。

#[test]
fn survey_parts_are_craftable() {
    let (items, recipes) = mw_play::default_items().unwrap();
    for key in [
        "survey_scroll",
        "survey_map_item",
        "tool_pick_survey",
        "gate_address_book",
    ] {
        let id = items.ids().find(|&i| items.get(i).key == key).unwrap();
        assert!(!recipes.makers(id).is_empty(), "{key} 没有配方");
    }
}
