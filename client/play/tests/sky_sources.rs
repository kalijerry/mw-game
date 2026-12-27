//! 空岛版：没有天然矿和地表植物时，只靠起岛物资、筛分台和嫁接，完整版拿得到的东西仍都拿得到。

#[allow(dead_code)]
mod reach_kit;

use std::collections::BTreeSet;

use mw_content::survival::{reachable_from, RAW};
use mw_items::source::Way;
use mw_items::{Grid, ItemRegistry, ItemStack, Kind, RecipeRegistry};
use mw_play::given_sources;
use reach_kit::{add, add_byproducts, dense_made, enriched, plant_made, poured};

const SIEVE: &str = include_str!("../../../crates/mw-packs/data/editions/sky/recipes/sieve.json");

/// 起岛就有的东西（水另算）。砾石和沙由圆石磨出来；星粒是站点产物，和地形无关。
const START: &str = "log cobble dirt stellar_particle";

/// 只当摆设的遗迹和库网废墟方块，空岛版不提供。
const DECOR: &str = "ruin_brick ruin_brick_cracked ruin_floor ruin_pillar ruin_stair \
                     vault_ceiling_cracked vault_floor_cracked vault_lamp_broken vault_wall_cracked";

fn catalog() -> (ItemRegistry, RecipeRegistry) {
    let (items, mut recipes) = mw_play::edition_items(mw_packs::Edition::Light).unwrap();
    add_byproducts(&items, &mut recipes);
    enriched(&items, &mut recipes);
    poured(&items, &mut recipes);
    plant_made(&items, &mut recipes);
    dense_made(&items, &mut recipes);
    (items, recipes)
}

/// 直接来源里除掉地形给的那些（`Way::World` 且 `keep_world` 为假）。
fn given(items: &ItemRegistry, recipes: &mut RecipeRegistry, keep_world: bool) {
    for (i, &(key, way, _)) in given_sources().iter().enumerate() {
        if keep_world || way != Way::World {
            let out = ItemStack::new(items.id(key).unwrap(), 1);
            add(recipes, format!("given_{i}"), "hand", vec![], out);
        }
    }
}

fn sky_table(items: &ItemRegistry) -> Vec<mw_items::Recipe> {
    let table = SIEVE.replacen("\"add\"", "\"recipes\"", 1);
    mw_items::recipe_data::parse(items, &table).unwrap()
}

#[test]
fn everything_survives_without_terrain() {
    let (items, mut normal) = catalog();
    let (_, mut sky) = catalog();
    given(&items, &mut normal, true);
    given(&items, &mut sky, false);
    for r in sky_table(&items) {
        sky.add(r).unwrap();
    }
    let raw = RAW.split_whitespace();
    let base = reachable_from(&items, &normal, raw, |_| true).unwrap();
    let have = reachable_from(&items, &sky, START.split_whitespace(), |_| true).unwrap();
    assert!(have.contains("sieve"), "起岛造不出筛分台");
    let lost: BTreeSet<&str> = base.difference(&have).map(String::as_str).collect();
    let decor: BTreeSet<&str> = DECOR.split_whitespace().collect();
    assert_eq!(lost, decor, "空岛版多出或少了拿不到的东西");
}

#[test]
fn hand_recipes_do_not_collide() {
    let (items, mut recipes) = mw_play::edition_items(mw_packs::Edition::Light).unwrap();
    let table = sky_table(&items);
    for r in &table {
        recipes.add(r.clone()).unwrap();
    }
    for r in &table {
        let Kind::Shapeless(inputs) = &r.kind else {
            continue;
        };
        let mut grid = Grid::new(3, 3);
        for (slot, &item) in inputs.iter().enumerate() {
            grid.cells.set(slot, Some(ItemStack::new(item, 1)));
        }
        assert_eq!(grid.preview(&recipes), Some(r.output), "{}", r.id);
    }
}
