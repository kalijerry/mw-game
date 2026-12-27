//! 生存工作台、种苗、围控和净化后的修复剂走同一套生产注册表。
#![cfg(feature = "factory")]
use mw_items::{Grid, ItemStack};
use mw_runtime::sites::{world_link::Stocked, Site};

#[test]
fn from_raw_material_to_a_clean_nursery() {
    let (items, recipes) = mw_play::default_items().unwrap();
    let craft = |keys: &str, expected: &str| {
        let mut grid = Grid::new(3, 3);
        for (slot, k) in keys.split_whitespace().enumerate() {
            grid.cells
                .set(slot, Some(ItemStack::new(items.id(k).expect(k), 1)));
        }
        let stack = grid.craft_once(&items, &recipes).expect(expected);
        assert_eq!(items.get(stack.item).key, expected);
        assert!(stack.count > 0);
    };
    craft("grass grass fiber", "herb_bundle");
    craft("fiber fiber grass", "organic_waste");
    craft("log herb_bundle quartz quartz", "harmony_wood_log");
    craft("harmony_wood_log", "harmony_wood_planks");
    craft("grass plank herb_bundle quartz", "harmony_wood_sapling");
    craft("organic_waste herb_bundle quartz", "harmony_fertilizer");
    craft("fiber fiber herb_extract glass", "cleansing_cloth");
    craft(
        "cleansing_cloth quartz organic_waste",
        "repair_paste_infused",
    );
    for (raw, seed) in [
        ("organic_waste", "decay"),
        ("coal", "blaze"),
        ("glass", "flow"),
        ("stone", "rigid"),
    ] {
        craft(
            &format!("herb_bundle grass {raw}"),
            &format!("crop_seed_{seed}"),
        );
    }
    assert!(mw_packs::has_site_page("base:harmony_wood_log"));
    assert!(mw_packs::pack_sites()
        .sites
        .iter()
        .any(|s| s.block == "base:harmony_wood_log" && s.target == mw_packs::GARDEN_ID));
    let mut g = mw_packs::Garden::place(&[]).unwrap();
    for item in [
        "harmony_wood_planks",
        "crop_seed_decay",
        "cleansing_cloth",
        "harmony_fertilizer",
    ] {
        g.edit("store", &[item, "1"]).unwrap();
    }
    g.advance(0, 480_000, 0);
    for item in ["sulfur", "repair_paste_infused", "organic_waste"] {
        assert!(items.id(item).is_some());
        assert!(g.stock().iter().any(|(k, _)| k == item));
    }
}

#[test]
fn garden_and_steel_sources_are_visible_and_quests_are_listed() {
    use mw_packs::quests::{default_layers, Book};
    let (items, recipes) = mw_play::default_items().unwrap();
    let book = mw_play::source_book(&items, &recipes);
    for id in [
        "harmony_wood_log",
        "sulfur",
        "coal",
        "glass",
        "quartz",
        "organic_waste",
        "repair_paste_infused",
    ] {
        assert!(
            book.of(id)
                .iter()
                .any(|s| s.needs.iter().any(|k| k == "harmony_wood_log")),
            "{id}"
        );
    }
    for metal in ["infused", "decay"] {
        let ingot = format!("{metal}_steel_ingot");
        assert!(!book.of(&ingot).is_empty());
        let (prefix, first) = if metal == "infused" {
            ("infused", 2)
        } else {
            ("decay_steel", 4)
        };
        for tool in ["axe", "pickaxe", "shovel", "hoe"] {
            if tool == "hoe" && first == 4 {
                continue;
            }
            for t in first..=first + 1 {
                let key = format!("{prefix}_{tool}_t{t}");
                assert!(!recipes.makers(items.id(&key).unwrap()).is_empty(), "{key}");
            }
        }
    }
    let layers = default_layers(|_| true).unwrap();
    let (quests, err) = Book::build(&layers);
    assert!(err.is_empty(), "{err:?}");
    for issue in quests.quality() {
        assert!(
            !issue.id.starts_with("magic:decay_bed_") && issue.id != "magic:decay",
            "{issue:?}"
        );
    }
    let chapter = quests
        .chapters()
        .iter()
        .find(|c| c.id == "magic:decay")
        .unwrap();
    let names: std::collections::BTreeMap<_, _> =
        include_str!("../../../assets/packs/default/lang/zh_cn.txt")
            .lines()
            .filter_map(|l| l.strip_prefix("item.")?.split_once(" = "))
            .collect();
    assert_eq!(
        quests.table(chapter, &|k| names.get(k).copied().unwrap_or(k).to_owned()),
        include_str!("../../../docs/design/quests/magic-decay.md")
    );
}
