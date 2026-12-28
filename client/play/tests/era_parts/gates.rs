//! 时代大工程：图纸是下一时代的入口，工程要的货不依赖下一时代，轻量版不变。

use mw_packs::Edition;
use std::collections::BTreeMap;

use super::{lost, reached, steps, Step};

/// 按时代先后的四项工程和各自结给的图纸。
const PROJECTS: [(&str, &str); 4] = [
    ("era_steam", "era_plan_electric"),
    ("era_electric", "era_plan_info"),
    ("era_info", "era_plan_smart"),
    ("era_smart", "era_plan_beyond"),
];

/// 一项工程要交的全部货（每个分项按第一种做法）。
fn goods(id: &str) -> Vec<String> {
    let book = mw_factory_host::builtin_book().unwrap();
    let phases = &book.get(id).unwrap().phases;
    let lots = phases.iter().flat_map(|p| &p.lots);
    let items = lots.flat_map(|l| l.specs[0].items.keys());
    items.cloned().collect()
}

/// 把工程算作一步：货齐了，加上三种台子，就拿到图纸。
pub(super) fn projects() -> Vec<Step> {
    let one = |(id, plan): (&str, &str)| {
        let mut need = goods(id);
        need.extend(["contract_desk", "contract_bench", "contract_site"].map(String::from));
        (need, vec![], vec![plan.to_string()], vec![])
    };
    PROJECTS.into_iter().map(one).collect()
}

/// 去掉某张图纸的来源后，这些下一时代的核心部件全部做不出；放回后什么都不缺。
#[test]
fn without_a_plan_the_next_era_does_not_start() {
    assert!(lost(&steps(true)).is_empty());
    let gates: [(&str, &[&str]); 3] = [
        ("era_plan_info", &INFO),
        ("era_plan_smart", &SMART),
        ("era_plan_beyond", &BEYOND),
    ];
    for (plan, keys) in gates {
        let mut all = steps(true);
        all.retain(|(_, _, out, _)| !out.iter().any(|k| k == plan));
        let lost = lost(&all);
        for key in keys {
            assert!(lost.iter().any(|k| k == key), "{key} 绕过了 {plan}");
        }
    }
}

const BEYOND: [&str; 8] = [
    "超越：warp_gate_core",
    "超越：warp_sector_bearing_a",
    "超越：warp_sector_power_a",
    "超越：warp_sector_control_a",
    "casing_t7",
    "control_board_t7",
    "drive_t7",
    "actuator_t7",
];
const INFO: [&str; 4] = [
    "信息：ic_g2",
    "control_board_t5",
    "control_board_t6",
    "control_board_t7",
];
const SMART: [&str; 5] = [
    "智能：ingot_tungsten",
    "智能：ic_g3",
    "智能：orb_reference",
    "casing_t6",
    "control_board_t6",
];

/// 去掉电气图纸，电缆和要电缆的发电设备一样都做不出；放回来就都做得出。
#[test]
fn without_the_electric_plan_there_is_no_cable_and_no_generator() {
    const POWER: [&str; 4] = ["cable", "generator", "hand_crank_t0", "essence_generator"];
    let mut all = steps(true);
    let have = reached(&all);
    assert!(POWER.iter().all(|k| have.contains(k)));
    all.retain(|(_, _, out, _)| !out.iter().any(|k| k == "era_plan_electric"));
    let have = reached(&all);
    let got: Vec<_> = POWER.iter().filter(|k| have.contains(**k)).collect();
    assert!(got.is_empty(), "绕过了电气图纸：{got:?}");
}

#[test]
fn a_project_needs_nothing_from_behind_its_own_plan() {
    for (i, (id, _)) in PROJECTS.into_iter().enumerate() {
        let mut all = steps(false);
        let later: Vec<&str> = PROJECTS[i..].iter().map(|p| p.1).collect();
        all.retain(|(_, _, out, _)| !out.iter().any(|k| later.contains(&k.as_str())));
        let have = reached(&all);
        let short: Vec<_> = goods(id)
            .into_iter()
            .filter(|k| !have.contains(k.as_str()))
            .collect();
        assert!(short.is_empty(), "{id} 会锁死，做不出：{short:?}");
    }
}

/// 三档光刻机每一种做法在完整版都要图纸，轻量版去掉图纸后一模一样。
#[test]
fn the_light_edition_builds_the_same_machines_without_a_plan() {
    let inputs = |edition| {
        let (items, recipes) = mw_play::edition_items(edition).unwrap();
        let mut out = BTreeMap::new();
        for key in ["wafer_stepper_t5", "wafer_stepper_t6", "wafer_stepper_t7"] {
            for made in recipes.makers(items.id(key).unwrap()) {
                let parts = made.ingredients();
                let named = parts
                    .iter()
                    .map(|s| (items.get(s.item).key.clone(), s.count));
                out.insert(made.id.clone(), named.collect::<BTreeMap<_, _>>());
            }
        }
        out
    };
    let mut full = inputs(Edition::Full);
    for (id, parts) in &mut full {
        assert_eq!(parts.remove("era_plan_info"), Some(1), "{id} 不要图纸");
    }
    assert_eq!(full, inputs(Edition::Light));
}

/// 轻量版的七档件不用星铂熔接炉，组件线控制器也不要图纸。
#[test]
fn the_light_edition_makes_tier_seven_parts_without_the_fuser() {
    let (items, recipes) = mw_play::edition_items(Edition::Light).unwrap();
    let makers = |key: &str| recipes.makers(items.id(key).unwrap());
    for key in ["casing_t7", "control_board_t7", "drive_t7"] {
        let elsewhere = makers(key)
            .into_iter()
            .any(|r| r.station != "star_fuser_t7");
        assert!(elsewhere, "{key} 在轻量版没有别的做法");
    }
    let plan = items.id("era_plan_beyond").unwrap();
    for r in makers("component_line_controller_t7") {
        let asks = r.ingredients().iter().any(|s| s.item == plan);
        assert!(!asks, "{} 要图纸", r.id);
    }
}

/// 轻量版和空岛版不装绕缆机：电缆仍是原来的三条配方，发电设备也不多要电缆。
#[test]
fn the_short_editions_keep_the_old_cable_and_generators() {
    for edition in [Edition::Light, Edition::Sky] {
        let (items, recipes) = mw_play::edition_items(edition).unwrap();
        let id = |key: &str| items.id(key).unwrap();
        assert!(recipes.makers(id("cable_winder")).is_empty());
        let stations: Vec<&str> = (recipes.makers(id("cable")).into_iter())
            .map(|r| r.station.as_str())
            .collect();
        assert_eq!(stations, ["hand", "assembler", "assembler"]);
        for (key, part) in [
            ("hand_crank_t0", "cable_t0"),
            ("essence_generator", "cable"),
        ] {
            for made in recipes.makers(id(key)) {
                let parts = made.ingredients();
                assert!(
                    parts.iter().all(|s| s.item != id(part)),
                    "{key} 多要了 {part}"
                );
            }
        }
    }
}

/// 轨道站从接单到拿图纸用到的东西（每个分项的每种规格、三种台子、成套箱、加印料、六档供电和搬运）
/// 在拿不到超越图纸时照样齐全，所以一样都不依赖七档件和星铂熔接炉。
#[test]
fn the_station_project_never_waits_for_tier_seven() {
    let mut all = steps(false);
    all.retain(|(_, _, out, _)| !out.iter().any(|k| k == "era_plan_beyond"));
    let have = reached(&all);
    for key in ["casing_t7", "control_board_t7", "drive_t7", "star_fuser_t7"] {
        assert!(!have.contains(key), "{key} 不该在图纸之前拿到");
    }
    let book = mw_factory_host::builtin_book().unwrap();
    let project = book.get("era_smart").unwrap();
    let specs = (project.phases.iter())
        .flat_map(|p| &p.lots)
        .flat_map(|l| &l.specs);
    let mut need: Vec<&str> = specs
        .flat_map(|s| s.items.keys().map(String::as_str))
        .collect();
    need.extend(["contract_desk", "contract_bench", "contract_site"]);
    need.extend(["era_station_crate", "paper", "coal"]);
    need.extend([
        "generator",
        "cable",
        "cable_t6",
        "transformer_t6",
        "pipe",
        "conveyor",
    ]);
    let short: Vec<_> = need.iter().filter(|k| !have.contains(**k)).collect();
    assert!(short.is_empty(), "轨道站会锁死，做不出：{short:?}");
}
