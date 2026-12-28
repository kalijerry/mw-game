//! 默认特性下两次装配结果一致、登记过的物品与配方都装进了游戏。从 `sandbox_acceptance.rs` 拆出以守单文件行数上限。
//! 同种子地形与落点一致见 `client/glue/tests/hosted/survival/seed_terrain.rs`。

#![cfg(all(feature = "factory", feature = "vault"))]

use mw_play::{default_blocks, default_items, resolve_pack_plan, PackConfig};
use mw_world::BlockRegistry;

/// 每个工位做每种成品各有几条配方。配方编号会随插入变动，所以按工位和成品认。
fn recipe_tally(
    items: &mw_items::ItemRegistry,
    recipes: &mw_items::RecipeRegistry,
) -> std::collections::BTreeMap<String, usize> {
    let mut out = std::collections::BTreeMap::new();
    for r in recipes.all() {
        let line = format!("{} {}", r.station, items.get(r.output.item).key);
        *out.entry(line).or_default() += 1;
    }
    out
}

#[test]
fn default_features_preserve_deterministic_seed_behavior() {
    let (a_items, a_recipes) = default_items().unwrap();
    let (b_items, b_recipes) = default_items().unwrap();
    // 物品和配方随时会加，这里不写总数。底座与内容包里的每一件都要装进游戏，
    // 各包另加的由 known_names.txt 防误删，加物品或配方不用改它。
    let keys = |items: &mw_items::ItemRegistry| -> Vec<String> {
        items.ids().map(|id| items.get(id).key.clone()).collect()
    };
    let ids = |recipes: &mw_items::RecipeRegistry| -> Vec<String> {
        recipes.all().iter().map(|r| r.id.clone()).collect()
    };
    assert_eq!(keys(&a_items), keys(&b_items));
    assert_eq!(ids(&a_recipes), ids(&b_recipes));
    let (items, recipes) = mw_content::default_items().unwrap();
    let lost: Vec<_> = items
        .ids()
        .map(|id| items.get(id).key.as_str())
        .filter(|k| a_items.id(k).is_none())
        .collect();
    assert!(lost.is_empty(), "物品没有装进游戏：{lost:?}");
    let tally = recipe_tally(&a_items, &a_recipes);
    let lost: Vec<_> = recipe_tally(&items, &recipes)
        .into_iter()
        .filter(|(what, n)| tally.get(what).is_none_or(|have| have < n))
        .collect();
    assert!(lost.is_empty(), "配方没有装进游戏：{lost:?}");
    #[cfg(all(feature = "farm", feature = "husbandry", feature = "combat"))]
    for line in include_str!("known_names.txt").lines() {
        let there = match line.split(' ').collect::<Vec<_>>()[..] {
            ["item", key] => a_items.id(key).is_some(),
            ["recipe", station, output, n] => tally
                .get(&format!("{station} {output}"))
                .is_some_and(|have| *have >= n.parse().unwrap()),
            _ => panic!("看不懂的一行：{line}"),
        };
        assert!(there, "游戏里不见了：{line}");
    }
    assert_eq!(
        default_blocks().unwrap().len(),
        default_blocks().unwrap().len()
    );

    let full = resolve_pack_plan(&PackConfig::default()).unwrap();
    assert!(full.contains("machine"));
    assert!(full.contains("vault"));
    let sandbox = resolve_pack_plan(&PackConfig::sandbox_only()).unwrap();
    assert!(!sandbox.contains("machine"));
    assert!(!sandbox.contains("vault"));
    assert!(!sandbox.contains("logistics"));
}

/// #5438 保留轻量版的十三条直接压制配方。完整版由压机和烧结炉出核。
#[test]
fn dense_cores_follow_the_selected_edition() {
    use mw_factory_host::dense_works::{Aim, DenseIds, MATERIALS};
    use mw_play::{edition_items, Edition};

    let (items, recipes) = default_items().unwrap();
    let full = recipe_tally(&items, &recipes);
    let (light_items, light_recipes) = edition_items(Edition::Light).unwrap();
    let light = recipe_tally(&light_items, &light_recipes);
    DenseIds::resolve(|key| items.id(key).map(|id| id.0))
        .expect("完整版的粉、坯、粉套和成品应齐全");
    for key in [
        "basalt",
        "coal",
        "copper",
        "gold",
        "iron",
        "lead",
        "nickel",
        "quartz",
        "red_crystal",
        "resin",
        "sulfur",
        "tin",
        "zinc",
    ] {
        let core = format!("dense_core_{key}");
        let direct = format!("dense_compressor {core}");
        assert_eq!(light.get(&direct), Some(&1), "轻量版 {core}");
        assert!(!full.contains_key(&direct), "完整版不应直接压出 {core}");
        let material = MATERIALS
            .iter()
            .find(|m| m.key == key)
            .unwrap_or_else(|| panic!("缺少材料 {key}"));
        assert!(material.takes(Aim::Storage));
        assert_eq!(DenseIds::core(material, Aim::Storage), core);
    }
}
