//! 从工坊基本材料逐道合成法阵、稳定器和三级台。

use mw_items::{Grid, ItemRegistry, ItemStack, RecipeRegistry};
use serde_json::json;
use std::collections::BTreeSet;

#[test]
fn from_workshop_materials_to_ritual_equipment() {
    let mut known: BTreeSet<_> =
        "stone grass fiber glass plank quartz iron_plate plate_bronze plate_brass plate_aluminum rod_bronze gear_brass gear_aluminum".split_whitespace().collect();
    let recipes: serde_json::Value =
        serde_json::from_str(include_str!("../data/magic_recipes.json")).unwrap();
    let chain = [
        "herb_bundle",
        "ritual_circle_mark",
        "ritual_altar",
        "ritual_planner",
        "ritual_circle_r3",
        "ritual_circle_r5",
        "ritual_circle_r7",
        "ritual_offering_stand",
        "ritual_trigger",
        "stabilizer_brick",
        "stable_core",
        "stability_press",
        "essence_pipe",
        "free_essence_vent",
        "instability_indicator",
        "infusion_pattern",
        "infusion_frame_t1",
        "infusion_frame_t2",
        "infusion_frame_t3",
        "infusion_table_t1",
        "infusion_table_t2",
        "infusion_table_t3",
    ];
    let defs: Vec<_> = known
        .iter()
        .copied()
        .chain(chain)
        .map(|k| json!({"key":k,"name":k,"category":"material"}))
        .collect();
    let items = ItemRegistry::from_json(&json!({"items":defs}).to_string()).unwrap();
    let rows: Vec<_> = recipes["recipes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| chain.contains(&r["output"]["item"].as_str().unwrap()))
        .collect();
    let book = RecipeRegistry::from_json(&items, &json!({"recipes":rows}).to_string()).unwrap();
    for item in chain {
        let row = rows
            .iter()
            .find(|r| r["output"]["item"] == item)
            .expect(item);
        let mut grid = Grid::new(3, 3);
        for (i, key) in row["shapeless"].as_array().unwrap().iter().enumerate() {
            let k = key.as_str().unwrap();
            assert!(known.contains(k), "{item} 缺 {k}");
            grid.cells
                .set(i, Some(ItemStack::new(items.id(k).unwrap(), 1)));
        }
        let product = grid.craft_once(&items, &book).expect(item);
        assert_eq!(items.get(product.item).key, item);
        assert!(product.count > 0);
        known.insert(item);
    }
}

#[test]
fn rite_chapter_is_complete_and_listed() {
    use mw_packs::quests::{default_layers, Book};
    let layers = default_layers(|_| true).unwrap();
    let (book, problems) = Book::build(&layers);
    assert!(problems.is_empty(), "{problems:?}");
    for problem in book.quality() {
        assert!(
            !problem.id.starts_with("magic:circle_") && problem.id != "magic:rites",
            "{problem:?}"
        );
    }
    let chapter = book
        .chapters()
        .iter()
        .find(|c| c.id == "magic:rites")
        .unwrap();
    let quests: Vec<_> = book.quests().filter(|q| q.chapter == chapter.id).collect();
    assert_eq!(quests.len(), 39);
    let lang = include_str!("../../../assets/packs/default/lang/zh_cn.txt");
    let names: std::collections::BTreeMap<_, _> = lang
        .lines()
        .filter_map(|l| l.strip_prefix("item.")?.split_once(" = "))
        .collect();
    let table = book.table(chapter, &|k| names.get(k).copied().unwrap_or(k).to_owned());
    assert_eq!(
        table,
        include_str!("../../../docs/design/quests/magic-rites.md")
    );
}
