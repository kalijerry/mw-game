//! 外域矿石挖到手要有去处。

#[test]
fn iridium_ore_is_separated_into_iridium() {
    let (items, recipes) = mw_content::default_items().unwrap();
    let made = recipes.makers(items.id("mat_iridium").unwrap());
    assert!(!made.is_empty(), "铱没有做法");
    assert!(!recipes.uses(items.id("ore_iridium").unwrap()).is_empty());
}
