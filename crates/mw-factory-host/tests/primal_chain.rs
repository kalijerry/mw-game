//! 原初合金整条链：从世界里挖得到的原料出发，炼原初合金要用的料和设备都造得出来。
//!
//! 合成与机器配方走 [`mw_content::survival::reachable`]；站点规则里的炼法不在配方表里，
//! 这里照各自的常量补成配方再推。

use mw_content::survival::reachable;
use mw_items::{ItemStack, Kind, Recipe, RecipeRegistry};
use mw_mod_endgame_site::{CATALYST_SMELTS, STAR_FORGE_SMELT};
use mw_mod_structure::{star_forge_blueprint, Slot};
use mw_world::BlockRegistry;

mod support;

/// 要造得出来的设备和部件（熔星炉按蓝图另行展开）。
const PARTS: [&str; 16] = [
    "particle_collector",
    "dense_compressor",
    "catalyst_brewer",
    "catalyst_regenerator",
    "catalyst_forge_controller",
    "catalyst_forge_shell",
    "catalyst_forge_item_in",
    "catalyst_forge_item_out",
    "catalyst_forge_catalyst_in",
    "catalyst_forge_residue_out",
    "catalyst_forge_coil_t7",
    "catalyst_forge_energy_port_t6",
    "star_forge_core_controller",
    "star_forge_smelt_bay",
    "star_forge_hot_out",
    "catalyst_precursor_t7",
];

fn add(recipes: &mut RecipeRegistry, station: &str, inputs: Vec<ItemStack>, output: ItemStack) {
    // 同一种产物可以有几种炼法，标识按登记顺序区分。
    let nth = recipes.all().len();
    recipes
        .add(Recipe {
            id: format!("site_{station}_{}_{nth}", output.item.0),
            station: station.to_owned(),
            kind: Kind::Process {
                inputs,
                time_ms: 1,
                energy: 1,
            },
            output,
        })
        .unwrap();
}

#[test]
fn primal_alloy_is_reachable_from_raw_resources() {
    let (items, mut recipes) = mw_content::endgame_items().unwrap();
    let one = |k: &str, n: u32| ItemStack::new(items.id(k).unwrap(), n);
    // 洗矿的副产、世界里长出来的树脂藤和赤晶簇不在配方表里。
    add(&mut recipes, "hand", vec![], one("tailings", 1));
    add(&mut recipes, "hand", vec![], one("specialty_resin_vine", 1));
    add(
        &mut recipes,
        "hand",
        vec![],
        one("specialty_red_crystal", 1),
    );
    // 成品芯片出自封装厂的工序，芯片链另有测试核对。
    for chip in mw_content::survival::PLANT_CHIPS
        .split_whitespace()
        .chain([mw_content::survival::PLANT_PARTS])
    {
        add(&mut recipes, "hand", vec![], one(chip, 1));
    }
    add(
        &mut recipes,
        "particle_collector",
        vec![],
        one("stellar_particle", 1),
    );
    // 浇铸出的物品（耐热膜）在流体配方里，整链由 `polymer_chain` 测试管。
    for r in mw_content::station_book().unwrap().fluids() {
        for (key, n) in &r.items_out {
            if key == "polyimide_film" {
                add(&mut recipes, &r.station, vec![], one(key, *n));
            }
        }
    }
    for (from, to) in STAR_FORGE_SMELT {
        if matches!(from, "catalyst_alloy_ingot" | "dense_core_coal") {
            add(
                &mut recipes,
                "star_forge_smelt_bay",
                vec![one(from, 1)],
                one(to, 1),
            );
        }
    }
    for smelt in &CATALYST_SMELTS {
        let inputs = smelt.inputs.iter().map(|&(k, n)| one(k, n)).collect();
        let (out, n) = smelt.output;
        add(
            &mut recipes,
            "catalyst_forge_controller",
            inputs,
            one(out, n),
        );
    }
    // 致密核出自分级压机和约束烧结炉，从矿石推到核由客户端的 `era_parts` 测试核对。
    for m in &mw_factory_host::dense_works::MATERIALS {
        let core = one(&format!("dense_core_{}", m.key), 1);
        add(&mut recipes, "hand", vec![], core);
    }
    let have = reachable(&items, &recipes, |_| true).unwrap();
    for k in [
        "clean_coal",
        "clean_iron",
        "clean_quartz",
        "powder_sleeve",
        "dense_press",
        "constraint_furnace",
        "relief_oven",
        "dense_core_coal",
        "dense_core_iron",
        "dense_core_gold",
        "dense_core_sulfur",
        "dense_core_resin",
        "dense_core_quartz",
        "chem_controller",
        "annealing_furnace",
        "superfine_iron",
        "powder_quartz",
        "powder_resin",
        "powder_sulfur",
        "powder_coal",
    ] {
        println!("{k} {}", have.contains(k));
    }
    let mut wanted: Vec<String> = PARTS.iter().map(|&k| k.to_owned()).collect();
    wanted.push("primal_alloy_ingot".to_owned());
    // 熔星炉外形上每个必装格子的方块。
    let reg = support::registry();
    let forge = star_forge_blueprint(&reg).unwrap();
    for cell in &forge.cells {
        let (Slot::Shell { allowed, optional }
        | Slot::Port {
            allowed, optional, ..
        }) = &cell.slot;
        if !optional {
            let name = &reg.def(allowed[0]).unwrap().name;
            let name = name.trim_start_matches("base:");
            // 台阶由沙盒那边给配方。
            if name != "stone_slab" {
                wanted.push(name.to_owned());
            }
        }
    }
    wanted.extend(
        [
            "catalyst_hand_flask",
            "catalyst_precursor_t4",
            "catalyst_precursor_t5",
            "catalyst_tank",
            "catalyst_drain_valve",
            "catalyst_forge_preview_panel",
            "star_ceramic_dust",
            "star_ceramic_ingot",
            "deco_star_ceramic_cracked",
            "deco_star_ceramic_chiseled",
            "deco_star_ceramic_overgrown",
            "star_fuel_depot",
            "plasma_tank",
            "plasma_condenser",
            "plasma_vaporizer",
            "hot_medium_generator",
            "deco_star_forge_graviton_panel",
            "deco_star_forge_phonon_conduit",
            "star_forge_ring_t1",
            "star_forge_ring_t2",
            "star_forge_ring_t3",
            "star_forge_energy_port_t7",
            "primal_ring_core",
            "primal_stabilizer_core",
            "primal_converge_core",
            "primal_cell_core",
            "star_forge_final_bay",
            "star_forge_cosmetic_console",
            "stellar_alloy_tiny_dust",
            "stellar_alloy_dust",
            "stellar_alloy_plate",
            "stellar_alloy_rod",
            "stellar_alloy_wire",
            "stellar_alloy_gear",
            "stellar_alloy_tube",
            "primal_alloy_tiny_dust",
            "primal_alloy_dust",
            "primal_alloy_plate",
            "primal_alloy_rod",
            "primal_alloy_wire",
            "primal_alloy_gear",
            "primal_alloy_tube",
        ]
        .map(String::from),
    );
    wanted.sort();
    wanted.dedup();
    wanted.retain(|k| !have.contains(k));
    assert!(wanted.is_empty(), "从原料够不到：{wanted:?}");
}
