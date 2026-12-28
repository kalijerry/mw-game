//! 空岛版：没有天然矿和地表植物时，只靠起岛物资、筛分台和嫁接，完整版拿得到的东西仍都拿得到。

#[allow(dead_code)]
mod reach_kit;

use std::collections::BTreeSet;

use mw_content::survival::{reachable_from, RAW};
use mw_items::source::Way;
use mw_items::{Grid, ItemRegistry, ItemStack, Kind, RecipeRegistry};
use mw_packs::Edition;
use mw_play::given_sources;
use reach_kit::{add, add_byproducts, dense_made, enriched, plant_made, poured};

/// 起岛就有的东西（水另算）。砾石和沙由圆石磨出来；星粒是站点产物，和地形无关。
const START: &str = "log cobble dirt stellar_particle";

/// 只当摆设的遗迹和库网废墟方块，空岛版不提供。
const DECOR: &str = "ruin_brick ruin_brick_cracked ruin_floor ruin_pillar ruin_stair \
                     vault_ceiling_cracked vault_floor_cracked vault_lamp_broken vault_wall_cracked";

fn catalog(edition: Edition) -> (ItemRegistry, RecipeRegistry) {
    let (items, mut recipes) = mw_play::edition_items(edition).unwrap();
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

#[test]
fn everything_survives_without_terrain() {
    let (items, mut normal) = catalog(Edition::Light);
    let (sky_items, mut sky) = catalog(Edition::Sky);
    given(&items, &mut normal, true);
    given(&sky_items, &mut sky, false);
    let raw = RAW.split_whitespace();
    let base = reachable_from(&items, &normal, raw, |_| true).unwrap();
    let have = reachable_from(&sky_items, &sky, START.split_whitespace(), |_| true).unwrap();
    assert!(have.contains("sieve"), "起岛造不出筛分台");
    assert!(have.contains("sanctum_gate"), "起岛造不出圣所之门");
    let lost: BTreeSet<&str> = base.difference(&have).map(String::as_str).collect();
    let decor: BTreeSet<&str> = DECOR.split_whitespace().collect();
    assert_eq!(lost, decor, "空岛版多出或少了拿不到的东西");
}

#[test]
fn hand_recipes_do_not_collide() {
    let (_, recipes) = mw_play::edition_items(Edition::Sky).unwrap();
    for r in recipes.all() {
        let Kind::Shapeless(inputs) = &r.kind else {
            continue;
        };
        if !r.id.starts_with("sky_") {
            continue;
        }
        let mut grid = Grid::new(3, 3);
        for (slot, &item) in inputs.iter().enumerate() {
            grid.cells.set(slot, Some(ItemStack::new(item, 1)));
        }
        assert_eq!(grid.preview(&recipes), Some(r.output), "{}", r.id);
    }
}

/// 随身 2×2 和工作台里的摆法不能全被别的配方盖住：每条空岛起步会用到的无序手工配方，
/// 同一产物至少有一条在随身格里按顺序摆得出来。
#[test]
fn pocket_recipes_are_not_shadowed() {
    let (items, recipes) = mw_play::edition_items(Edition::Sky).unwrap();
    let mut made: std::collections::BTreeMap<_, Vec<bool>> = Default::default();
    for r in recipes.all() {
        let Kind::Shapeless(inputs) = &r.kind else {
            continue;
        };
        if r.station != "hand" || inputs.len() > 4 {
            continue;
        }
        let mut grid = Grid::new(2, 2);
        for (slot, &item) in inputs.iter().enumerate() {
            grid.cells.set(slot, Some(ItemStack::new(item, 1)));
        }
        let ok = grid.preview(&recipes) == Some(r.output);
        made.entry(r.output.item).or_default().push(ok);
    }
    let shadowed: Vec<_> = made
        .iter()
        .filter(|(_, tries)| !tries.contains(&true))
        .map(|(&item, _)| items.get(item).key.clone())
        // 蓝冰在随身格里一直让位给别的摆法，工作台里能合，空岛任务也用不到。
        .filter(|key| key != "blue_ice")
        .collect();
    assert!(shadowed.is_empty(), "随身格里合不出：{shadowed:?}");
}

/// 同一种料换筛网就换一套产物，只放料和那张网时自动开的就是它。
#[test]
fn each_mesh_selects_its_own_recipe() {
    let (_, recipes) = mw_play::edition_items(Edition::Sky).unwrap();
    let mut seen = BTreeSet::new();
    for r in recipes.all() {
        if !r.station.starts_with("sieve") {
            continue;
        }
        let keys: Vec<_> = r.ingredients().iter().map(|s| s.item).collect();
        assert!(seen.insert((r.station.clone(), keys.clone())), "{}", r.id);
        if let [source, _] = keys[..] {
            let bare = recipes.all().iter().find(|o| {
                o.station == r.station && o.ingredients().iter().map(|s| s.item).eq([source])
            });
            assert!(bare.is_none(), "{} 会被单料配方抢先", r.id);
        }
    }
}

/// 起步不能绕圈：怪物、种植、工序这些“直接来源”一个都不算，只靠起岛物资和配方，
/// 就得做得出筛分台和第一张筛网。
#[test]
fn the_first_sieve_needs_nothing_sifted() {
    let (items, recipes) = mw_play::edition_items(Edition::Sky).unwrap();
    let mut early = RecipeRegistry::default();
    for r in recipes.all() {
        if !r.station.starts_with("sieve") {
            early.add(r.clone()).unwrap();
        }
    }
    let have = reachable_from(&items, &early, START.split_whitespace(), |_| true).unwrap();
    for key in ["sieve", "fiber"] {
        assert!(have.contains(key), "不靠筛分拿不到 {key}");
    }
}

/// 实验室终端的每一步都要一种部件：三个版本都得造得出，不然那一步就锁死了。
#[test]
fn every_lab_part_can_be_made_in_every_edition() {
    let parts = "gene_bank_t2 mutagen_chamber_t4 template_writer_t4 growth_vat_t5 sampler_t2 \
                 injector_t2 acclimator_t3 incubator_t2 ferment_vat culture_vat_t3";
    for edition in Edition::ALL {
        let sky = edition == Edition::Sky;
        let (items, mut recipes) = catalog(edition);
        given(&items, &mut recipes, !sky);
        let start = if sky { START } else { RAW };
        let have = reachable_from(&items, &recipes, start.split_whitespace(), |_| true).unwrap();
        for part in parts.split_whitespace() {
            assert!(have.contains(part), "{} 版造不出 {part}", edition.id());
        }
    }
}
