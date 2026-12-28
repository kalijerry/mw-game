//! 门地址簿在工作台做得出来。

#[test]
fn survey_parts_are_craftable() {
    let (items, recipes) = mw_play::default_items().unwrap();
    let id = items
        .ids()
        .find(|&i| items.get(i).key == "gate_address_book")
        .unwrap();
    assert!(!recipes.makers(id).is_empty(), "gate_address_book 没有配方");
}
