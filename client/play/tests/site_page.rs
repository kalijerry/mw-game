//! 站点页涉及的物品登记。页面与按钮的玩法测试见 `client/glue/tests/hosted/lab_pages.rs`。

#[test]
fn every_farm_crop_produces_an_item_that_exists() {
    let (items, _) = mw_play::default_items().unwrap();
    let text = include_str!("../../../crates/mw-mod-farm/data/crops.json");
    let produce: Vec<&str> = text
        .split("\"produce\": \"base:")
        .skip(1)
        .filter_map(|rest| rest.split('"').next())
        .collect();
    assert_eq!(produce.len(), text.matches("\"produce\"").count());
    for name in produce {
        assert!(items.id(name).is_some(), "没有物品 {name}");
    }
}
