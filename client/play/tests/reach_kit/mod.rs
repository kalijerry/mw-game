//! 可达性核对共用：把单产物配方表看不见的产出（副产、富集、流体配方、厂房工序、直接来源）补成配方。

use mw_mod_magic::ENRICH_ORES;
use std::collections::BTreeSet;

use mw_content::shard_items::{
    comb_byproducts, era_byproducts, farm_byproducts, mix_byproducts, ore_byproducts,
    ore_grade_byproducts, ore_route_byproducts, recycle_byproducts,
};
use mw_items::{ItemRegistry, ItemStack, Kind, Recipe, RecipeRegistry};
use mw_play::given_sources;

pub fn add(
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
pub fn add_byproducts(items: &ItemRegistry, recipes: &mut RecipeRegistry) {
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
pub fn enriched(items: &ItemRegistry, recipes: &mut RecipeRegistry) {
    for (i, &(ore, cluster)) in ENRICH_ORES.iter().enumerate() {
        let id = |k: &str| items.id(k).unwrap_or_else(|| panic!("没有物品 {k}"));
        let input = vec![ItemStack::new(id(ore), 1)];
        let out = ItemStack::new(id(cluster), 1);
        add(recipes, format!("enrich_{i}"), "hand", input, out);
    }
}

/// 浇铸、铸造控制器这类流体配方出的物品，单产物配方表里没有：按同样的工位和进料补成配方。
/// 流体本身出不出得来由各自的整链测试管。
pub fn poured(items: &ItemRegistry, recipes: &mut RecipeRegistry) {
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
pub fn plant_made(items: &ItemRegistry, recipes: &mut RecipeRegistry) {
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
pub fn dense_made(items: &ItemRegistry, recipes: &mut RecipeRegistry) {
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

pub fn given(items: &ItemRegistry, recipes: &mut RecipeRegistry) {
    for (i, &(key, ..)) in given_sources().iter().enumerate() {
        let id = items.id(key).unwrap_or_else(|| panic!("没有物品 {key}"));
        let out = ItemStack::new(id, 1);
        add(recipes, format!("given_{i}"), "hand", vec![], out);
    }
}
