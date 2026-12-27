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
    assert!(has("echo_shard", Way::Mob));
    for n in 1..=6 {
        assert!(has(&format!("realm_ground_{n}"), Way::World));
        assert!(has(&format!("specialty_realm_{n}"), Way::World));
    }
    for tier in 1..=7 {
        let sample = format!("region_sample_t{tier}");
        let drill = format!("core_drill_t{tier}");
        assert!(book.of(&sample).iter().any(|s| s.needs.contains(&drill)));
    }
    assert!(has("star_mark_crystal", Way::Plant));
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

/// 世界里挖得到的矿都有来历。漏登记一种，查询栏查不到它，体量统计也会把整条链算成拿不到。
#[test]
fn every_world_ore_has_a_source() {
    let (items, recipes) = mw_play::default_items().unwrap();
    let book = mw_play::source_book(&items, &recipes);
    use mw_world::BlockRegistry;
    let mut blocks = mw_world::Registry::new();
    mw_worldgen::Palette::register(&mut blocks).unwrap();
    let dug: std::collections::BTreeSet<String> = (0..blocks.len())
        .filter_map(|i| blocks.def(mw_world::BlockId(i as _)))
        .filter(|d| d.name.split([':', '_']).any(|w| w == "ore"))
        .filter_map(|d| mw_sandbox::mapping::drop_for_block(&items, &d.name))
        .collect();
    let extended = mw_worldgen::palette_ore::EXTENDED_ORE_NAMES
        .iter()
        .filter_map(|n| mw_sandbox::mapping::drop_for_block(&items, &format!("base:ore_{n}")));
    let dug: std::collections::BTreeSet<String> = dug.into_iter().chain(extended).collect();
    let raw = mw_content::survival::RAW.split_whitespace();
    let lost: Vec<&str> = dug
        .iter()
        .map(String::as_str)
        .chain(raw)
        .filter(|k| {
            book.of(k).is_empty() && items.id(k).is_some_and(|i| recipes.makers(i).is_empty())
        })
        .collect();
    assert!(
        dug.contains("ore_bauxite"),
        "矿石名单不该漏掉铝土矿：{dug:?}"
    );
    assert!(lost.is_empty(), "这些矿没有来历：{lost:?}");
}

#[test]
fn infusion_products_are_listed() {
    let (items, recipes) = mw_play::default_items().unwrap();
    let book = mw_play::source_book(&items, &recipes);
    for r in mw_mod_magic::INFUSION_RECIPES {
        assert!(items.id(r.id).is_some(), "{} 没登记", r.id);
        let listed = book
            .of(r.id)
            .iter()
            .any(|s| s.way == Way::Interact && s.needs.iter().any(|n| n == "infusion_table_t1"));
        assert!(listed, "{} 查不到注谐来源（缺料会让它不登记）", r.id);
    }
}

#[test]
fn reusable_launch_returns_a_booster_to_the_dock() {
    let (items, recipes) = mw_play::default_items().unwrap();
    let book = mw_play::source_book(&items, &recipes);
    assert!(book.of("rocket_booster_used").iter().any(|s| {
        s.way == Way::Plant
            && ["rocket_reusable", "propellant_can", "crawler_dock_t6"]
                .iter()
                .all(|key| s.needs.iter().any(|need| need == *key))
    }));
}

#[cfg(feature = "factory")]
#[test]
fn circuit_prize_requires_a_board_and_a_working_circuit() {
    let (items, recipes) = mw_play::default_items().unwrap();
    let book = mw_play::source_book(&items, &recipes);
    let sources = book.of("vault_pedestal");
    assert_eq!(sources.len(), 1);
    assert_eq!(sources[0].way, Way::Interact);
    for key in [
        "vault_board_circuit",
        "vault_board_border",
        "vault_source",
        "vault_wire_straight",
        "vault_lamp",
    ] {
        assert!(sources[0].needs.iter().any(|need| need == key));
        assert!(!recipes.makers(items.id(key).unwrap()).is_empty());
    }
}
