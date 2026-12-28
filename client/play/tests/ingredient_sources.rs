//! 配方链不断：任何配方要的料和工位，生存里都拿得到。
//!
//! 从挖得到的原料出发推到不动点。世界和站点规则给出、配方表里没有的东西列在 `mw_play::given_sources`；
//! 目前确实没有来源的列在 [`MISSING`]。新加配方引入的断点会让这里失败；补上来源后把那一行删掉。

mod reach_kit;

use std::collections::BTreeSet;

use mw_items::{ItemRegistry, ItemStack, RecipeRegistry};
use reach_kit::{add, add_byproducts, dense_made, enriched, given, plant_made, poured};

/// 还没有来源的料：`(物品, 归谁补)`。
const MISSING: &[(&str, &str)] = &[];

/// 要用到却拿不到的：没有任何配方产出的料，加上补齐它们以后仍然绕不出来的
/// （只靠互相转化、没有起点，例如熔了铸、铸了熔）。
fn blocking(items: &ItemRegistry, recipes: &mut RecipeRegistry) -> BTreeSet<String> {
    let book = mw_content::station_book().unwrap();
    let mut wanted = BTreeSet::new();
    for r in recipes.all() {
        wanted.extend(
            r.ingredients()
                .iter()
                .map(|s| items.get(s.item).key.clone()),
        );
        wanted.insert(r.station.clone());
    }
    for r in book.fluids() {
        wanted.extend(r.items_in.iter().map(|(k, _)| k.clone()));
        wanted.insert(r.station.clone());
    }
    let fluid_made: BTreeSet<&str> = book
        .fluids()
        .iter()
        .flat_map(|r| r.items_out.iter().map(|(k, _)| k.as_str()))
        .collect();
    let have = mw_content::survival::reachable(items, recipes, |_| true).unwrap();
    let roots: BTreeSet<String> = wanted
        .iter()
        .filter(|k| !have.contains(*k) && !fluid_made.contains(k.as_str()))
        .filter(|k| items.id(k).is_some_and(|i| recipes.makers(i).is_empty()))
        .cloned()
        .collect();
    for (i, key) in roots.iter().enumerate() {
        let out = ItemStack::new(items.id(key).unwrap(), 1);
        add(recipes, format!("root_{i}"), "hand", vec![], out);
    }
    let have = mw_content::survival::reachable(items, recipes, |_| true).unwrap();
    let cycles = wanted
        .into_iter()
        .filter(|k| !have.contains(k) && items.id(k).is_some());
    roots.iter().cloned().chain(cycles).collect()
}

#[test]
fn every_ingredient_has_a_source() {
    let (items, mut recipes) = mw_play::default_items().unwrap();
    add_byproducts(&items, &mut recipes);
    enriched(&items, &mut recipes);
    given(&items, &mut recipes);
    poured(&items, &mut recipes);
    plant_made(&items, &mut recipes);
    dense_made(&items, &mut recipes);
    let found = blocking(&items, &mut recipes);
    let listed: BTreeSet<String> = MISSING.iter().map(|m| m.0.to_owned()).collect();
    let new: Vec<_> = found.difference(&listed).collect();
    let fixed: Vec<_> = listed.difference(&found).collect();
    assert!(new.is_empty(), "新的断点（没有来源的料）：{new:?}");
    assert!(
        fixed.is_empty(),
        "这些已经有来源，从 MISSING 删掉：{fixed:?}"
    );
}

/// 没有合成配方也说得通的机器：只给创造模式，或配方归别的工作。
const UNCRAFTED_MACHINES: &[(&str, &str)] = &[];

/// 有窗口的机器（不当配料的也算）生存里都造得出来。
#[test]
fn every_machine_can_be_built() {
    let (items, mut recipes) = mw_play::default_items().unwrap();
    add_byproducts(&items, &mut recipes);
    enriched(&items, &mut recipes);
    given(&items, &mut recipes);
    blocking(&items, &mut recipes);
    let have = mw_content::survival::reachable(&items, &recipes, |_| true).unwrap();
    let lost: BTreeSet<String> = mw_content::shell_window_blocks()
        .unwrap()
        .iter()
        .map(|b| b.trim_start_matches("base:").to_owned())
        .filter(|k| items.id(k).is_some() && !have.contains(k))
        .collect();
    let listed: BTreeSet<String> = UNCRAFTED_MACHINES.iter().map(|m| m.0.to_owned()).collect();
    let new: Vec<_> = lost.difference(&listed).collect();
    let fixed: Vec<_> = listed.difference(&lost).collect();
    assert!(new.is_empty(), "生存里造不出来的机器：{new:?}");
    assert!(fixed.is_empty(), "这些已经造得出来，从清单删掉：{fixed:?}");
}

/// 四层遗迹各自的保底材料。普通补给仍须通过原来的配方链检查。
#[test]
fn ruin_chest_roots_match_the_four_floors() {
    use mw_items::source::Way;

    let expected = [
        "ruin_trace",
        "ruin_scrap_gear",
        "ruin_scrap_motor",
        "ruin_scrap_board",
        "ruin_scrap_coil",
        "ruin_scrap_valve",
        "ruin_scrap_casing",
    ];
    let mut roots = Vec::new();
    for &(item, way, note) in mw_play::given_sources() {
        if note == "ruin_chest" {
            assert_eq!(way, Way::Structure);
            roots.push(item);
        }
    }
    assert_eq!(roots, expected);

    // 铁镐是普通补给，和保底材料一样能查到箱子，但没有混入上面的配方起点。
    let (items, recipes) = mw_play::default_items().unwrap();
    let book = mw_play::source_book(&items, &recipes);
    for item in expected.into_iter().chain(["iron_pick"]) {
        let count = book
            .of(item)
            .iter()
            .filter(|s| s.way == Way::Structure && s.note == "ui.source.ruin_chest")
            .count();
        assert_eq!(count, 1, "{item}");
    }
}
