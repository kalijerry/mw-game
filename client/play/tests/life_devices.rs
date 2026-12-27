//! 从已有材料沿实际工作台配方制作祭坛配件。
#![cfg(all(feature = "factory", feature = "farm"))]
use mw_items::{Grid, ItemStack, Kind};
use std::collections::BTreeSet;

#[test]
fn build_life_devices() {
    let (items, recipes) = mw_play::default_items().unwrap();
    let mut available = BTreeSet::from([
        "glass",
        "produce_wheat",
        "fiber",
        "plate_steel",
        "plate_titanium",
        "quartz",
        "plate_bronze",
        "plate_brass",
        "stone",
        "bone_meal",
        "bucket",
        "torch",
        "gear",
        "chest",
    ]);
    for name in [
        "organic_waste",
        "rune_blank",
        "life_altar_rune_orb",
        "life_altar_rune_capacity",
        "life_altar_rune_speed",
        "sigil_grow",
        "sigil_light",
        "sigil_water",
        "life_altar_base",
        "life_altar_rune_efficiency",
        "life_altar_rune_flow",
        "life_orb_t1",
        "life_orb_t2",
        "life_orb_t3",
        "area_harvester",
        "area_collector",
        "area_lighter",
        "area_irrigator",
    ] {
        let id = items.id(name).unwrap();
        let recipe = recipes
            .makers(id)
            .into_iter()
            .find(|r| {
                matches!(&r.kind, Kind::Shaped { .. })
                    && r.ingredients()
                        .iter()
                        .all(|s| available.contains(items.get(s.item).key.as_str()))
            })
            .unwrap_or_else(|| panic!("无法制作{name}"));
        let Kind::Shaped { w, cells, .. } = &recipe.kind else {
            unreachable!()
        };
        let mut grid = Grid::new(3, 3);
        for (i, cell) in cells.iter().enumerate() {
            grid.cells.set(
                i / *w * 3 + i % *w,
                cell.map(|item| ItemStack::new(item, 1)),
            );
        }
        let made = grid.craft_once(&items, &recipes).unwrap();
        assert_eq!(items.get(made.item).key, name);
        if name == "organic_waste" {
            assert_eq!(made.count, 4);
        }
        available.insert(name);
    }
}

#[test]
fn life_chapter_follows_the_live_recipe_book() {
    use mw_packs::quests::{Book, Layer, Task};
    let chapter = Layer::from_json(include_str!(
        "../../../crates/mw-packs/data/quests/magic/16-magic-life.json"
    ))
    .unwrap();
    let (book, mut issues) = Book::build([&chapter]);
    issues.extend(book.quality());
    assert!(issues.is_empty(), "{issues:?}");
    let (items, recipes) = mw_play::default_items().unwrap();
    for q in book.quests() {
        for task in &q.tasks {
            if let Task::Craft { item, .. } = task {
                for key in item.all() {
                    assert!(
                        recipes
                            .makers(items.id(key).unwrap())
                            .iter()
                            .any(|r| r.is_grid()),
                        "{key}"
                    );
                }
            }
        }
    }
}
