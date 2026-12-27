//! 轻量版七件核心和“万象仪”：七选五能合成，每件核心从原料可达。

use mw_content::survival::{reachable_from, FAR_RAW, HOME_RAW, VAULT_RAW};
use mw_items::{Grid, ItemRegistry, ItemStack, Kind, RecipeRegistry};
use mw_packs::Edition;

const CORES: [&str; 7] = [
    "omni_core_factory",
    "omni_core_magic",
    "omni_core_kitchen",
    "omni_core_apiary",
    "omni_core_expedition",
    "omni_core_voyage",
    "omni_core_village",
];

/// 配方表之外由世界和站点给的料。
const SITE_MADE: &str = "resonance_crystal harmony_alloy_ingot herb_extract ore_cluster_iron \
    deep_crystal cinder_shard rift_dust specialty_red_crystal \
    specialty_resin_vine dish_cake_choc dish_burger_meat_cheese dish_brew_grape \
    dish_soup_pumpkin dish_sweet_nut comb_field comb_wax comb_silk comb_amber \
    produce_wheat raw_meat flower_violet ore_lead";

/// 现在只有整座工厂做得出的料。#4845 在轻量版补上单机配方后删掉这一行。
const PLANT_ONLY: &str = "ingot_steel ic_g2";

fn build(edition: Edition) -> (ItemRegistry, RecipeRegistry) {
    let mut ordered = mw_packs::builtin().manifests();
    ordered.extend(edition.manifest());
    super::build(&mw_runtime::PackPlan { ordered }).unwrap()
}

/// 在 3×3 工作台里摆上这几件，做出来的是什么。
fn craft(items: &ItemRegistry, recipes: &RecipeRegistry, keys: &[&str]) -> Option<String> {
    let mut grid = Grid::new(3, 3);
    for (at, key) in keys.iter().enumerate() {
        grid.cells
            .set(at, Some(ItemStack::new(items.id(key).unwrap(), 1)));
    }
    grid.preview(recipes).map(|s| items.get(s.item).key.clone())
}

#[test]
fn any_five_cores_make_the_instrument_and_four_do_not() {
    let (items, recipes) = build(Edition::Light);
    let mut fives = 0;
    for mask in 0u32..1 << CORES.len() {
        let pick: Vec<&str> = (0..CORES.len())
            .filter(|i| mask & (1 << i) != 0)
            .map(|i| CORES[i])
            .collect();
        let made = craft(&items, &recipes, &pick);
        if pick.len() == 5 {
            fives += 1;
            assert_eq!(made.as_deref(), Some("omni_instrument"), "{pick:?}");
        } else {
            assert_eq!(made, None, "{pick:?}");
        }
    }
    assert_eq!(fives, 21);
    let repeated = [CORES[0], CORES[0], CORES[1], CORES[2], CORES[3]];
    assert_eq!(craft(&items, &recipes, &repeated), None);
}

#[test]
fn every_core_is_reachable_from_raw_materials() {
    let (items, recipes) = build(Edition::Light);
    let raw = [HOME_RAW, VAULT_RAW, FAR_RAW, SITE_MADE, PLANT_ONLY];
    let raw = raw.iter().flat_map(|r: &&str| r.split_whitespace());
    let have = reachable_from(&items, &recipes, raw, |_| true).unwrap();
    let missing: Vec<String> = CORES
        .iter()
        .chain(&["omni_instrument"])
        .flat_map(|key| recipes.makers(items.id(key).unwrap()))
        .flat_map(|r| r.ingredients())
        .map(|s| items.get(s.item).key.clone())
        .filter(|k| !have.contains(k))
        .collect();
    assert_eq!(missing, Vec::<String>::new());
    assert!(have.contains("omni_instrument"));
    // 核心是整机一次做完的批量配方，件数不超过几十。
    for core in CORES {
        let makers = recipes.makers(items.id(core).unwrap());
        let [recipe] = makers[..] else {
            panic!("{core} 应当恰好一条配方");
        };
        let Kind::Process { inputs, .. } = &recipe.kind else {
            panic!("{core} 应当在设备里做");
        };
        assert!((4..=6).contains(&inputs.len()), "{core}");
        assert!(inputs.iter().all(|s| s.count <= 32), "{core}");
    }
}

/// 只能拿一次的东西不能当料：核心和万象仪要能做第二件，多人世界里人人都做得出。
#[test]
fn nothing_one_off_is_consumed() {
    let (items, recipes) = build(Edition::Light);
    for key in CORES.iter().chain(&["omni_instrument"]) {
        for recipe in recipes.makers(items.id(key).unwrap()) {
            for stack in recipe.ingredients() {
                let used = &items.get(stack.item).key;
                let one_off = used == "sanctum_trophy"
                    || used.contains("trophy_")
                    || used.starts_with("medal_");
                assert!(!one_off, "{key} 用了只能拿一次的 {used}");
            }
        }
    }
}

#[test]
fn the_full_edition_has_no_way_to_make_them() {
    let (items, recipes) = build(Edition::Full);
    for key in CORES.iter().chain(&["omni_instrument"]) {
        assert!(recipes.makers(items.id(key).unwrap()).is_empty(), "{key}");
    }
}
