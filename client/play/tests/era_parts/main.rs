//! 每个时代的核心部件都要能从世界里挖得到的料一路做出来，不给任何外部供料。
//!
//! 和 `mw-content` 的可达性测试不同，这里把整厂工序、流体配方和它们的设备都算进去：
//! 芯片、铝、硫酸这类料在几座厂之间互相供料时，锁成环就会失败。

use mw_items::source::Way;
use std::collections::BTreeSet;
mod gates;

/// 时代 → 主材料和专属件；一到七档的四种组件另外逐档核对。
const ERAS: &[(&str, &[&str])] = &[
    ("青铜", &["ingot_bronze"]),
    ("铁器", &["iron_ingot"]),
    ("蒸汽", &["ingot_steel", "ingot_brass"]),
    ("电气", &["ingot_aluminum", "vacuum_tube", "circuit"]),
    (
        "信息",
        &["ingot_titanium", "boule_silicon", "ic_g2", "server_node"],
    ),
    ("智能", &["ingot_tungsten", "ic_g3", "orb_reference"]),
    (
        "超越",
        &[
            "ingot_platinum",
            "stellar_alloy_ingot",
            "warp_gate_core",
            "warp_seg_structure",
            "warp_seg_power",
            "warp_seg_control",
            "warp_seg_assembly",
        ],
    ),
];
/// 支线（魔法、养蜂、农牧、探险）的物品和设备前缀。支线不是通关必做，去掉它们主线仍要做得出。
const SIDE: &[&str] = &[
    "infusion_",
    "brew_",
    "ritual_",
    "harmony_",
    "inscri",
    "potion_",
    "charm_",
    "resonance_crystal",
    "bee_",
    "comb_",
    "wild_hive",
    "apiary",
    "pollen",
    "hive_",
    "produce_",
    "syrup_",
    "culture_",
    "vault_growth",
    "rift_",
    "cinder_",
    "sanctum_",
    "specialty_",
    "reef_",
    "ruin_",
    "volcanic_glass",
    "cooled_basalt",
    "deep_crystal",
];
const PARTS: [&str; 4] = ["casing", "control_board", "drive", "actuator"];

/// 一道工序：要的物品（含设备）、要的流体、出的物品、出的流体。
type Step = (Vec<String>, Vec<String>, Vec<String>, Vec<String>);

/// `side` 为假时不算种养来源。
fn steps(side: bool) -> Vec<Step> {
    let (items, recipes) = mw_play::default_items().unwrap();
    let sources = mw_play::source_book(&items, &recipes);
    let stations = mw_play::station_book().unwrap();
    let keys = |list: &[(String, u32)]| list.iter().map(|(k, _)| k.clone()).collect::<Vec<_>>();
    let mut all: Vec<Step> = Vec::new();
    for id in items.ids() {
        let key = &items.get(id).key;
        // 箱子和怪物掉的不算，只认挖得到、种得出、做得成的。
        let earned =
            |w: Way| !matches!(w, Way::Structure | Way::Mob) && (side || !matches!(w, Way::Farm));
        let plan = key.starts_with("era_plan_"); // 图纸只由时代工程结给，下面按工程要的货算
        for s in sources.of(key).iter().filter(|s| !plan && earned(s.way)) {
            all.push((s.needs.clone(), vec![], vec![key.clone()], vec![]));
        }
    }
    for r in recipes.all() {
        let mut need: Vec<String> = (r.ingredients().iter())
            .map(|s| items.get(s.item).key.clone())
            .collect();
        if r.station != "hand" {
            need.push(r.station.clone());
        }
        let out = items.get(r.output.item).key.clone();
        all.push((need, vec![], vec![out], vec![]));
    }
    for f in stations.fluids() {
        let mut need = keys(&f.items_in);
        need.push(stations.worker(f).unwrap_or(&f.station).to_owned());
        all.push((
            need,
            keys(&f.fluids_in),
            keys(&f.items_out),
            keys(&f.fluids_out),
        ));
    }
    for s in mw_factory_host::plant_steps() {
        let names = |list: &[(&str, u32)]| list.iter().map(|(k, _)| k.to_string()).collect();
        let mut need: Vec<String> = names(s.inputs);
        need.push(s.block.trim_start_matches("base:").to_owned());
        all.push((need, vec![], names(s.outputs), vec![]));
    }
    all.extend(gates::projects());
    let (parts, feeds, plasma) = mw_content::survival::PLASMA_STEP;
    let own = |list: &[&str]| list.iter().map(|k| k.to_string()).collect::<Vec<_>>();
    all.push((own(parts), own(feeds), vec![], own(plasma)));
    all
}

#[test]
fn every_era_makes_its_own_parts_from_the_ground_up() {
    let lost = lost(&steps(true));
    assert!(lost.is_empty(), "从矿石做不出来：{lost:?}");
}

#[test]
fn no_main_line_part_needs_a_side_line() {
    let mut steps = steps(false);
    let of_side = |k: &String| SIDE.iter().any(|p| k.starts_with(p));
    let all = steps.len();
    steps.retain(|(need, _, out, _)| !need.iter().chain(out).any(of_side));
    assert!(
        all - steps.len() > 100,
        "支线前缀对不上，这条测试没有筛掉东西"
    );
    let lost = lost(&steps);
    assert!(lost.is_empty(), "主线必经的料只能靠支线拿到：{lost:?}");
}

/// 时代末的大工程要收服务器，而钨是下一个时代的入口：完整版做服务器一路都不许碰钨。
#[test]
fn a_server_can_be_built_without_tungsten() {
    let mut steps = steps(false);
    steps.retain(|(need, _, _, _)| !need.iter().any(|k| k.contains("tungsten")));
    assert!(reached(&steps).contains("server_node"));
}

/// 重核热线吃的料和设备都从矿石来，不靠它自己的产物；主线部件也不靠它。
#[test]
fn the_hot_line_starts_from_ore_and_the_main_line_does_not_need_it() {
    const MADE: [&str; 4] = [
        "heavy_target_spent",
        "island_nuclide",
        "long_heavy_nuclide",
        "nuclide_shards",
    ];
    const NEEDS: &str =
        "heavy_target_thin heavy_target_medium heavy_target_thick light_ion_ampoule \
        neutron_capsule heavy_target_station nuclide_splitter nuclide_latch \
        nuclide_fixer transfer_tube_t7";
    let mut steps = steps(true);
    let all = steps.len();
    steps.retain(|(_, _, out, _)| !out.iter().any(|k| MADE.contains(&k.as_str())));
    assert!(all > steps.len(), "热线产物没登记来源");
    let have = reached(&steps);
    let short: Vec<_> = NEEDS.split(' ').filter(|k| !have.contains(k)).collect();
    assert!(short.is_empty(), "热线开不了工，做不出：{short:?}");
    let lost = lost(&steps);
    assert!(lost.is_empty(), "主线必经的料只能靠热线拿到：{lost:?}");
}

/// 量子线从矿石做到装满一座塔；它的产物只让别处更省，主线部件不靠它。
#[test]
fn the_quantum_line_starts_from_ore_and_the_main_line_does_not_need_it() {
    const NEEDS: &str = "quantum_cabinet quantum_annealer dilution_stage chip_mount mu_panel \
        qubit_pair qubit_odd helium3_charge control_harness \
        control_harness_mux problem_tape quantum_sensor";
    let mut steps = steps(true);
    let without = |steps: &mut Vec<Step>, item: &str| {
        let all = steps.len();
        steps.retain(|(_, _, out, _)| !out.iter().any(|k| k == item));
        assert!(all > steps.len(), "{item} 没登记来源");
    };
    without(&mut steps, "ratio_card");
    let have = reached(&steps);
    let short: Vec<_> = NEEDS.split(' ').filter(|k| !have.contains(k)).collect();
    assert!(short.is_empty(), "量子机开不了工，做不出：{short:?}");
    // 连芯片也没有，主线照样做得完。
    without(&mut steps, "qubit_die");
    let lost = lost(&steps);
    assert!(lost.is_empty(), "主线必经的料只能靠量子线拿到：{lost:?}");
}

/// 致密核从矿石做起，五族前处理、压制、烧结一步都绕不开；机器都不靠它自己的产物。
#[test]
fn dense_cores_start_from_ore_and_need_every_step() {
    use mw_factory_host::dense_works::{Aim, DenseIds, MATERIALS};
    let all = steps(true);
    let have = reached(&all);
    let cores = || MATERIALS.iter().map(|m| DenseIds::core(m, Aim::Storage));
    let lost = cores().find(|k| !have.contains(k.as_str()));
    assert_eq!(lost, None, "做不出");
    for key in ["dense_press", "constraint_furnace", "powder_sleeve"] {
        let mut without = steps(true);
        without.retain(|(_, _, out, _)| !out.iter().any(|k| k == key));
        let have = reached(&without);
        let short = cores().find(|k| have.contains(k.as_str()));
        assert_eq!(short, None, "不用 {key} 也能做出");
    }
}

/// 反复推演，返回做得出的全部物品。
fn reached(steps: &[Step]) -> BTreeSet<&str> {
    let mut have = BTreeSet::<&str>::new();
    let mut fluids = BTreeSet::from(["water"]);
    loop {
        let before = (have.len(), fluids.len());
        for (need, pour, out, drain) in steps {
            if need.iter().all(|k| have.contains(k.as_str()))
                && pour.iter().all(|k| fluids.contains(k.as_str()))
            {
                have.extend(out.iter().map(String::as_str));
                fluids.extend(drain.iter().map(String::as_str));
            }
        }
        if before == (have.len(), fluids.len()) {
            break;
        }
    }
    have
}

/// 做不出的主材料、核心部件和跃迁门。
fn lost(steps: &[Step]) -> Vec<String> {
    let have = reached(steps);
    let mut lost: Vec<String> = (ERAS.iter())
        .flat_map(|(era, keys)| keys.iter().map(move |k| (*era, *k)))
        .filter(|(_, k)| !have.contains(k))
        .map(|(era, k)| format!("{era}：{k}"))
        .collect();
    let parts = PARTS
        .iter()
        .flat_map(|p| (1..=7).map(move |t| format!("{p}_t{t}")));
    lost.extend(parts.filter(|k| !have.contains(k.as_str())));
    lost
}

#[test]
fn every_contract_item_is_made_on_the_main_line() {
    let main_line = steps(false);
    let have = reached(&main_line);
    // 货格里报的是正式物品键；清单里写别名，这项货就永远交不齐。
    let items = mw_play::default_items().unwrap().0;
    let mut missing = BTreeSet::new();
    for contract in mw_factory_host::builtin_book().unwrap().contracts() {
        for lot in contract.phases.iter().flat_map(|p| &p.lots) {
            let wanted = lot.specs.iter().flat_map(|s| s.items.keys());
            missing.extend(
                wanted
                    .chain(lot.swap.keys())
                    .filter(|k| {
                        let real = items.id(k).map(|id| items.get(id).key.as_str());
                        real != Some(k.as_str())
                            || (!have.contains(k.as_str()) && !lot.swap.contains_key(*k))
                    })
                    .cloned(),
            );
        }
    }
    // 货款写错键名会一直欠着发不出来。
    for contract in mw_factory_host::builtin_book().unwrap().contracts() {
        let paid = contract.phases.iter().flat_map(|p| p.reward.keys());
        missing.extend(paid.filter(|k| items.id(k).is_none()).cloned());
    }
    assert!(missing.is_empty(), "合同要的货主线做不出来：{missing:?}");
}

#[test]
fn the_phase_reference_needs_all_modules_supplies_and_experiments() {
    let all = steps(false);
    for missing in [
        "orb_hub_ship",
        "orb_grid_ship",
        "orb_air_ship",
        "orb_lab_ship",
        "orb_power_ship",
        "orb_ice_ship",
        "orb_crystal_ship",
        "orb_fiber_ship",
        "orb_alloy_ship",
    ] {
        let mut without = all.clone();
        without.retain(|(_, _, out, _)| !out.iter().any(|k| k == missing));
        let unreachable = lost(&without);
        assert!(
            unreachable.iter().any(|k| k.ends_with("orb_reference")),
            "{missing}"
        );
    }
}
