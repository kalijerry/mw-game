//! 物品来源表：抽查几类来历，并保证说明都有语言条目。

use mw_items::source::Way;

#[test]
fn sources_come_from_real_tables() {
    let (items, recipes) = mw_play::default_items().unwrap();
    let book = mw_play::source_book(&items, &recipes);
    let stations = mw_play::station_book().unwrap();
    let has = |item: &str, way: Way| book.of(item).iter().any(|s| s.way == way);
    assert!(has("cobble", Way::Mine), "挖石头得圆石");
    assert!(has("log", Way::World));
    assert!(has("berry", Way::Farm));
    assert!(has("seed_wheat", Way::Mine));
    assert!(has("iron_pick", Way::Structure));
    assert!(has("bone", Way::Mob));
    assert!(has("raw_fish", Way::Interact));
    assert!(book
        .uses("stone")
        .iter()
        .any(|u| u.product == Some("cobble")));
    let bread = &book.of("dish_bake_wheat")[0];
    assert_eq!(bread.way, Way::Plant);
    for need in ["flour_wheat", "stove_hub", "cookware_earth_oven"] {
        assert!(bread.needs.iter().any(|n| n == need), "烤饼缺 {need}");
    }
    assert!(has("flour_wheat", Way::Plant), "灶台上能磨面");
    assert!(book
        .uses("cookware_earth_oven")
        .iter()
        .any(|u| u.product == Some("dish_bake_wheat")));
    let plate = mw_factory_host::plant_steps().next().unwrap();
    assert!(has(plate.outputs[0].0, Way::Plant), "整厂产物有来历");
    // 来历卡最多摆十格。
    for id in items.ids() {
        for s in book.of(&items.get(id).key) {
            let kinds: std::collections::BTreeSet<_> = s.needs.iter().collect();
            assert!(kinds.len() <= 10, "{} 的来历放不下", items.get(id).key);
        }
    }
    assert!(book.uses("coal").iter().any(|u| u.product.is_none()));
    let zh = include_str!("../../../assets/packs/default/lang/zh_cn.txt");
    for id in items.ids() {
        for s in book.of(&items.get(id).key) {
            let line = format!("\n{} = ", s.note);
            assert!(zh.contains(&line), "缺语言条目 {}", s.note);
        }
    }
    let none: Vec<&str> = items
        .ids()
        .filter(|&id| {
            let key = &items.get(id).key;
            let fluid = stations.fluids().iter();
            recipes.makers(id).is_empty()
                && book.of(key).is_empty()
                && !fluid.flat_map(|f| &f.items_out).any(|(k, _)| k == key)
        })
        .map(|id| items.get(id).key.as_str())
        .collect();
    println!("没有任何来源：{} / {}", none.len(), items.ids().count());
    println!("{none:?}");
}

#[test]
fn infusion_products_are_listed() {
    let (items, recipes) = mw_play::default_items().unwrap();
    let book = mw_play::source_book(&items, &recipes);
    for r in mw_mod_magic::INFUSION_RECIPES {
        assert!(items.id(r.id).is_some(), "{} 没登记", r.id);
        let listed = book
            .of(r.id)
            .into_iter()
            .any(|s| s.way == Way::Interact && s.needs.iter().any(|n| n == "infusion_table_t1"));
        assert!(listed, "{} 查不到注谐来源（缺料会让它不登记）", r.id);
    }
}
