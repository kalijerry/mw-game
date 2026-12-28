//! 轻量版的机器与材料：每台机器不靠整座厂房就做得出来，升档只多本档的料。

use mw_items::{ItemRegistry, RecipeRegistry};
use mw_packs::survival::{reachable_from, FAR_RAW, HOME_RAW, VAULT_RAW};
use std::collections::BTreeSet;

/// 本文件核对的两份差异。
const MACHINES: &str =
    include_str!("../../../../crates/mw-packs/data/editions/light/recipes/machines.json");
const MATERIALS: &str =
    include_str!("../../../../crates/mw-packs/data/editions/light/recipes/materials.json");

/// 熔铸、电解这几类流体设备。轻量版的短做法不该绕到它们身上。
const FLUID_LINE: [&str; 4] = ["melter_", "caster_", "electrolyzer_", "foundry_controller_"];

fn light() -> (ItemRegistry, RecipeRegistry) {
    let mut ordered = mw_packs::builtin().manifests();
    ordered.extend(mw_packs::Edition::Light.manifest());
    super::build(&mw_runtime::PackPlan { ordered }).unwrap()
}

/// 主世界矿脉里能挖到、但通用原料表没列的矿。
const VEIN_ORES: [&str; 3] = ["ore_gold", "ore_lead", "ore_silver"];

/// 三档执行件在电解机里硬化（流体配方，这里的可达性不算流体产线），当作已经拿到；
/// 轻量版的四到六档执行件拿它起步。
const FROM_FLUID_LINE: [&str; 1] = ["actuator_t3"];

/// 不经过厂房和流体产线拿得到的物品键。钨矿要到远外域采。
fn reach(items: &ItemRegistry, recipes: &RecipeRegistry) -> BTreeSet<String> {
    let raw = [HOME_RAW, VAULT_RAW, FAR_RAW];
    let raw = raw.iter().flat_map(|list| list.split_whitespace());
    let raw = raw.chain(VEIN_ORES).chain(FROM_FLUID_LINE);
    let single = |station: &str| !FLUID_LINE.iter().any(|p| station.starts_with(p));
    reachable_from(items, recipes, raw, single).unwrap()
}

/// 差异里某一段（`replace` 或 `add`）的成品键。
fn outputs(json: &str, section: &str) -> Vec<String> {
    let file: serde_json::Value = serde_json::from_str(json).unwrap();
    let entries = file[section].as_array().unwrap();
    let key = |e: &serde_json::Value| e["output"]["item"].as_str().unwrap().to_owned();
    entries.iter().map(key).collect()
}

#[test]
fn every_tiered_machine_and_material_is_reachable() {
    let (items, recipes) = light();
    let have = reach(&items, &recipes);
    let wanted = [
        outputs(MATERIALS, "add"),
        outputs(MACHINES, "add"),
        outputs(MACHINES, "replace"),
    ];
    let missing: Vec<_> = wanted
        .iter()
        .flatten()
        .filter(|key| !have.contains(*key))
        .collect();
    assert!(missing.is_empty(), "做不出来：{missing:?}");
}

/// 一台二到七档机器只吃：上一档同名机器、本档机壳、电路。机壳和电路各只有一层。
#[test]
fn upgraded_machines_use_at_most_two_layers() {
    let (items, recipes) = light();
    let key = |id| items.get(id).key.as_str();
    let machines: BTreeSet<_> = outputs(MACHINES, "replace").into_iter().collect();
    let parts: BTreeSet<_> = outputs(MACHINES, "add").into_iter().collect();
    for recipe in recipes.all() {
        let out = key(recipe.output.item);
        if !machines.contains(out) {
            continue;
        }
        let inputs: Vec<_> = recipe.ingredients().iter().map(|s| key(s.item)).collect();
        // 同一成品另有的旧做法（例如用电池组装储电柜）不在本单范围。
        if !inputs.iter().any(|k| k.starts_with("casing_t")) {
            continue;
        }
        let base = out.rsplit_once("_t").map_or(out, |(base, _)| base);
        for input in inputs {
            let same = input.rsplit_once("_t").map_or(input, |(base, _)| base);
            let casing = input.starts_with("casing_t");
            assert!(
                input == "circuit" || casing || same == base,
                "{out} 还要 {input}"
            );
        }
    }
    // 机壳、驱动件、控制板直接用本档主材做，不逐档套用上一档。
    for recipe in recipes.all() {
        let out = key(recipe.output.item);
        if parts.contains(out) && recipe.station == "assembler" {
            for stack in recipe.ingredients() {
                assert!(!parts.contains(key(stack.item)), "{out} 套用了别的部件");
            }
        }
    }
}

/// 熔炉按放进去的料认配方，同样种数时认表里靠前的那条：硅板的料不能和烧玻璃撞在一起。
#[test]
fn the_furnace_makes_both_glass_and_vault_silicon() {
    use mw_items::ItemStack;
    use mw_mod_containers::{step_furnace, Burn, FURNACE_FUEL_SLOT, FURNACE_OUTPUT_SLOT};
    let (items, recipes) = light();
    let stack = |key: &str, n| Some(ItemStack::new(items.id(key).unwrap(), n));
    let smelted = |second: Option<&str>| {
        let mut slots = vec![None; 4];
        slots[0] = stack("sand", 2);
        slots[1] = second.and_then(|k| stack(k, 1));
        slots[FURNACE_FUEL_SLOT as usize] = stack("coal", 1);
        step_furnace(&mut slots, &mut Burn::default(), &items, &recipes, 4_000);
        let out = slots[FURNACE_OUTPUT_SLOT as usize].expect("烧出东西");
        items.get(out.item).key.clone()
    };
    assert_eq!(smelted(None), "glass");
    assert_eq!(smelted(Some("coal")), "vault_silicon");
    assert_eq!(smelted(Some("charcoal")), "vault_silicon");
}
