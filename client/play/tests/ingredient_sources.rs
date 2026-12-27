//! 配方链不断：任何配方要的料和工位，生存里都拿得到。
//!
//! 从挖得到的原料出发推到不动点。世界和站点规则给出、配方表里没有的东西列在 `mw_play::given_sources`；
//! 目前确实没有来源的列在 [`MISSING`]。新加配方引入的断点会让这里失败；补上来源后把那一行删掉。

use mw_mod_magic::ENRICH_ORES;
use std::collections::BTreeSet;

use mw_content::shard_items::{
    comb_byproducts, era_byproducts, farm_byproducts, mix_byproducts, ore_byproducts,
    ore_grade_byproducts, ore_route_byproducts, recycle_byproducts,
};
use mw_items::{ItemRegistry, ItemStack, Kind, Recipe, RecipeRegistry};
use mw_play::given_sources;

/// 还没有来源的料：`(物品, 归谁补)`。
const MISSING: &[(&str, &str)] = &[];

fn add(
    recipes: &mut RecipeRegistry,
    id: String,
    station: &str,
    inputs: Vec<ItemStack>,
    out: ItemStack,
) {
    let kind = Kind::Process {
        inputs,
        time_ms: 1,
        energy: 1,
    };
    recipes
        .add(Recipe {
            id,
            station: station.to_owned(),
            kind,
            output: out,
        })
        .unwrap();
}

/// 副产在单产物配方表里看不见，逐条补成同料同工位的配方。
fn add_byproducts(items: &ItemRegistry, recipes: &mut RecipeRegistry) {
    let exists = |k: &str| items.id(k).is_some();
    let all = [
        ore_byproducts(),
        ore_grade_byproducts(),
        ore_route_byproducts(),
        farm_byproducts(&exists),
        era_byproducts(&exists),
        mix_byproducts(&exists),
        comb_byproducts(&exists),
        recycle_byproducts(&exists),
    ];
    for (i, (from, key, n)) in all.into_iter().flatten().enumerate() {
        let Some(r) = recipes.get(&from).cloned() else {
            continue;
        };
        let Some(out) = items.id(&key) else { continue };
        let id = format!("side_{i}");
        add(
            recipes,
            id,
            &r.station,
            r.ingredients(),
            ItemStack::new(out, n),
        );
    }
}

/// 富集台不走配方表，照它自己的矿石表补成“矿石出矿晶”。
fn enriched(items: &ItemRegistry, recipes: &mut RecipeRegistry) {
    for (i, &(ore, cluster)) in ENRICH_ORES.iter().enumerate() {
        let id = |k: &str| items.id(k).unwrap_or_else(|| panic!("没有物品 {k}"));
        let input = vec![ItemStack::new(id(ore), 1)];
        let out = ItemStack::new(id(cluster), 1);
        add(recipes, format!("enrich_{i}"), "hand", input, out);
    }
}

/// 浇铸、铸造控制器这类流体配方出的物品，单产物配方表里没有：按同样的工位和进料补成配方。
/// 流体本身出不出得来由各自的整链测试管。
fn poured(items: &ItemRegistry, recipes: &mut RecipeRegistry) {
    let book = mw_content::station_book().unwrap();
    for (i, r) in book.fluids().iter().enumerate() {
        let stack = |(k, n): &(String, u32)| Some(ItemStack::new(items.id(k)?, *n));
        let inputs: Option<Vec<_>> = r.items_in.iter().map(stack).collect();
        let Some(inputs) = inputs else { continue };
        for (j, out) in r.items_out.iter().filter_map(stack).enumerate() {
            let id = format!("poured_{i}_{j}");
            // “chem_controller”这类是一族设备的总称，落到干得了的那一档上。
            let station = book.worker(r).unwrap_or(&r.station);
            add(recipes, id, station, inputs.clone(), out);
        }
    }
}

/// 跃迁门的组件出自各厂专用线，不在配方表里：从这些组件往上，把做出它们和它们投料的
/// 工厂工序按投料和设备补成配方。
fn plant_made(items: &ItemRegistry, recipes: &mut RecipeRegistry) {
    let steps: Vec<_> = mw_factory_host::plant_steps().collect();
    let mut wanted: BTreeSet<&str> = mw_content::GATE_PIECES.iter().map(|p| p.0).collect();
    let mut used = BTreeSet::new();
    loop {
        let before = used.len();
        for (n, step) in steps.iter().enumerate() {
            if step.outputs.iter().any(|o| wanted.contains(o.0)) && used.insert(n) {
                wanted.extend(step.inputs.iter().map(|i| i.0));
            }
        }
        if used.len() == before {
            break;
        }
    }
    let id = |k: &str| items.id(k).unwrap_or_else(|| panic!("没有物品 {k}"));
    for n in used {
        let step = &steps[n];
        for (j, &(out, count)) in step.outputs.iter().enumerate() {
            let inputs = step.inputs.iter();
            let inputs = inputs.map(|&(k, n)| ItemStack::new(id(k), n)).collect();
            let out = ItemStack::new(id(out), count);
            add(recipes, format!("plant_{n}_{j}"), step.block, inputs, out);
        }
    }
}

/// 压坯和三种取向的致密核由分级压机、约束烧结炉给出，不在配方表里。
fn dense_made(items: &ItemRegistry, recipes: &mut RecipeRegistry) {
    use mw_factory_host::dense_works::{Aim, DenseIds, HOT_SLEEVE, MATERIALS, SLEEVE};
    let one = |k: &str| ItemStack::new(items.id(k).unwrap_or_else(|| panic!("没有物品 {k}")), 1);
    let mut step = |station: &str, from: &[&str], to: &str| {
        let inputs = from.iter().map(|k| one(k)).collect();
        let id = format!("dense_{}_{to}", from[0]);
        add(recipes, id, station, inputs, one(to));
    };
    for m in &MATERIALS {
        let (powder, blank) = (DenseIds::powder(m, true), DenseIds::blank(m));
        step("dense_press", &[&powder, SLEEVE], &blank);
        step("constraint_furnace", &[&blank], HOT_SLEEVE);
        for aim in Aim::ALL.into_iter().filter(|&a| m.takes(a)) {
            step("constraint_furnace", &[&blank], &DenseIds::core(m, aim));
        }
    }
}

fn given(items: &ItemRegistry, recipes: &mut RecipeRegistry) {
    for (i, &(key, ..)) in given_sources().iter().enumerate() {
        let id = items.id(key).unwrap_or_else(|| panic!("没有物品 {key}"));
        let out = ItemStack::new(id, 1);
        add(recipes, format!("given_{i}"), "hand", vec![], out);
    }
}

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
