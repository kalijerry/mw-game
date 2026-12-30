//! 智能时代（Issue #6065）里程碑、任务链与远外域/终局工位规划校验测试。

use mw_autoplay::endgame::{EndgamePhase, EndgamePlan, PARTICLE_COLLECTOR, STELLAR_PARTICLE};
use mw_autoplay::goals_factory::{
    era_rig_stations, needs_factory_vault_order, needs_far_voyage, FACTORY_ERA7_STATIONS,
    FACTORY_FAR_VOYAGE_GOAL, FACTORY_GOALS, FACTORY_VAULT_ORDER_GOAL,
};
use mw_autoplay::rigs::{is_rig_station, plan_rig_layout, required_module_keys, ENDGAME_RIG_SPECS};
use mw_autoplay::voyage::{
    block_matches_key, plan_capsule_layout, plan_cargo_port_layout, plan_drill_layout,
    plan_voyage_fuel, summarize_parts, total_fuel_units, VoyagePhase, VoyagePlan, FAR_DIMENSION,
    FAR_ORE_TUNGSTEN, FAR_ORE_URANIUM, FAR_REGION, FAR_ROUND_TRIP_FUEL, VOYAGE_BEACON,
    VOYAGE_CONSOLE, VOYAGE_HULL, VOYAGE_NOSE, VOYAGE_PAD, VOYAGE_TANK,
};
use mw_world::{BlockPos, Coord};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

fn load_quest_json(file: &str) -> Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../crates/mw-packs/data/quests/machine")
        .join(file);
    let raw = std::fs::read_to_string(&path).expect("read quest json");
    serde_json::from_str(&raw).expect("parse quest json")
}

fn collect_task_keys(doc: &Value) -> BTreeSet<String> {
    let mut keys = BTreeSet::new();
    for quest in doc["quests"].as_array().into_iter().flatten() {
        for task in quest["tasks"].as_array().into_iter().flatten() {
            for field in ["item", "block"] {
                if let Some(s) = task.get(field).and_then(Value::as_str) {
                    keys.insert(s.to_string());
                } else if let Some(arr) = task.get(field).and_then(Value::as_array) {
                    keys.extend(arr.iter().filter_map(Value::as_str).map(str::to_string));
                }
            }
        }
    }
    keys
}

fn has_cycle(
    id: &str,
    graph: &BTreeMap<String, Vec<String>>,
    visiting: &mut BTreeSet<String>,
    visited: &mut BTreeSet<String>,
) -> bool {
    if visited.contains(id) {
        return false;
    }
    if !visiting.insert(id.to_string()) {
        return true;
    }
    let cyclic = graph
        .get(id)
        .is_some_and(|deps| deps.iter().any(|d| has_cycle(d, graph, visiting, visited)));
    visiting.remove(id);
    visited.insert(id.to_string());
    cyclic
}

#[test]
fn smart_era_goals_follow_info_and_precede_beyond() {
    let smart: Vec<usize> = FACTORY_GOALS
        .iter()
        .enumerate()
        .filter_map(|(i, g)| (g.era == "智能").then_some(i))
        .collect();
    assert_eq!(smart.len(), 3);
    let start = smart[0];
    assert_eq!(smart, vec![start, start + 1, start + 2]);

    assert_eq!(FACTORY_GOALS[start - 1].era, "信息");
    assert_eq!(FACTORY_GOALS[start - 1].name, FACTORY_VAULT_ORDER_GOAL);
    assert_eq!(FACTORY_GOALS[start + 3].era, "超越");
    assert!(FACTORY_GOALS[start + 3]
        .items
        .contains(&("dense_core_iron", 1)));

    let tungsten = FACTORY_GOALS[start];
    assert_eq!(tungsten.name, FACTORY_FAR_VOYAGE_GOAL);
    assert_eq!(tungsten.items, &[("plate_tungsten", 4)]);
    assert_eq!(tungsten.minutes, 300);

    let comp = FACTORY_GOALS[start + 1];
    assert_eq!(comp.name, "五档组件");
    assert_eq!(
        comp.items,
        &[
            ("casing_t5", 4),
            ("control_board_t5", 2),
            ("drive_t5", 2),
            ("actuator_t5", 2),
        ]
    );
    assert_eq!(comp.minutes, 360);

    let particle = FACTORY_GOALS[start + 2];
    assert_eq!(particle.name, "星际微粒");
    assert_eq!(particle.items, &[(STELLAR_PARTICLE, 1)]);
    assert_eq!(particle.minutes, 360);

    assert!(needs_far_voyage("智能", FACTORY_FAR_VOYAGE_GOAL));
    assert!(!needs_far_voyage("智能", "五档组件"));
    assert!(!needs_far_voyage("智能", "星际微粒"));
    assert!(!needs_far_voyage("信息", FACTORY_FAR_VOYAGE_GOAL));
    assert!(!needs_factory_vault_order("智能", FACTORY_FAR_VOYAGE_GOAL));
}

#[test]
fn smart_quest_chapter_chain_is_acyclic_and_covers_tungsten_to_t6() {
    let doc = load_quest_json("07-smart.json");
    assert_eq!(doc["chapters"][0]["id"].as_str(), Some("machine:smart"));
    assert_eq!(doc["chapters"][0]["title"]["zh"].as_str(), Some("智能时代"));

    let mut graph: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for quest in doc["quests"].as_array().expect("quests array") {
        let id = quest["id"].as_str().expect("quest id").to_string();
        let deps = quest
            .get("requires")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        graph.insert(id, deps);
    }
    for dep in graph.values().flatten() {
        assert!(graph.contains_key(dep), "缺失前置任务 {dep}");
    }
    let (mut visiting, mut visited) = (BTreeSet::new(), BTreeSet::new());
    for id in graph.keys() {
        assert!(
            !has_cycle(id, &graph, &mut visiting, &mut visited),
            "存在循环依赖 {id}"
        );
    }

    let keys = collect_task_keys(&doc);
    for required in [
        "foundry_controller_t5",
        FAR_ORE_TUNGSTEN,
        "tungsten_concentrate",
        "chem_controller_t5",
        "tungsten_oxide",
        "powder_tungsten",
        "ingot_tungsten",
        "plate_tungsten",
        "rod_tungsten",
        "gear_tungsten",
        "casing_t6",
        "control_board_t6",
        "drive_t6",
    ] {
        assert!(keys.contains(required), "machine:smart 缺少 {required}");
    }
}

#[test]
fn smart_subchapters_cover_tungsten_orbit_alloy_bio_photonic_and_refractory() {
    let checks: &[(&str, &str)] = &[
        ("07-smart-tungsten.json", "w_carbide"),
        ("07-smart-refractory.json", "die_tungsten"),
        ("07-smart-alloy.json", "superalloy_ingot"),
        ("07-smart-bio.json", "bio_fermenter"),
        ("07-smart-photonic.json", "optical_fiber"),
        ("07-smart-orbit.json", "orb_hub_ship"),
        ("07-smart-orbitworks.json", "station_panel"),
        ("07-smart-datacenter.json", "server_node"),
    ];
    for &(file, anchor) in checks {
        let doc = load_quest_json(file);
        assert!(
            !doc["quests"].as_array().expect("quests").is_empty(),
            "{file} 为空"
        );
        let keys = collect_task_keys(&doc);
        assert!(keys.contains(anchor), "{file} 缺少锚点 {anchor}");
    }
}

#[test]
fn far_voyage_plan_and_layouts_hold_on_64bit_coords() {
    assert_eq!(FAR_DIMENSION, "base:far");
    assert_eq!(FAR_REGION, "far");
    assert!(block_matches_key("base:ore_tungsten", FAR_ORE_TUNGSTEN));
    assert!(block_matches_key("base:ore_uranium", FAR_ORE_URANIUM));
    assert!(block_matches_key("base:voyage_beacon", VOYAGE_BEACON));

    let origins = [
        BlockPos::new(0, 64, 0),
        BlockPos::new(6_000_000_000_i64 as Coord, -24, -9_000_000_000_i64 as Coord),
    ];
    for origin in origins {
        let capsule = plan_capsule_layout(origin);
        assert_eq!(capsule.len(), 20);
        assert_eq!(
            capsule.iter().map(|p| p.pos).collect::<BTreeSet<_>>().len(),
            20
        );
        let summary = summarize_parts(&capsule);
        for part in [
            (VOYAGE_PAD, 9),
            (VOYAGE_CONSOLE, 1),
            (VOYAGE_TANK, 8),
            (VOYAGE_HULL, 1),
            (VOYAGE_NOSE, 1),
        ] {
            assert!(summary.contains(&part), "missing {part:?}");
        }
        let drill = plan_drill_layout(origin);
        assert_eq!(drill.len(), 7);
        assert_eq!(
            drill.iter().map(|p| p.pos).collect::<BTreeSet<_>>().len(),
            7
        );
        let port = plan_cargo_port_layout(origin);
        assert_eq!(port.len(), 23);
        assert_eq!(
            port.iter().map(|p| p.pos).collect::<BTreeSet<_>>().len(),
            23
        );
    }

    assert_eq!(
        plan_voyage_fuel(FAR_ROUND_TRIP_FUEL, [1, 0, 0, 0, 0])
            .expect("xenon")
            .units(),
        FAR_ROUND_TRIP_FUEL
    );
    assert_eq!(
        plan_voyage_fuel(FAR_ROUND_TRIP_FUEL, [0, 1, 1, 20, 0])
            .expect("mixed")
            .units(),
        FAR_ROUND_TRIP_FUEL
    );
    assert_eq!(
        plan_voyage_fuel(FAR_ROUND_TRIP_FUEL, [0, 0, 3, 19, 1]),
        None
    );
    assert!(total_fuel_units([1, 0, 0, 0, 0]) >= FAR_ROUND_TRIP_FUEL);

    let mut plan = VoyagePlan::new(origins[1], 64, 8);
    assert_eq!(plan.phase, VoyagePhase::PrepareParts);
    plan.mark_parts_ready();
    plan.mark_capsule_built();
    assert_eq!(plan.phase, VoyagePhase::LoadFuel);
    assert!(plan.load_fuel(FAR_ROUND_TRIP_FUEL));
    plan.mark_arrived_far();
    assert_eq!(plan.phase, VoyagePhase::MineFarOres);
    assert!(!plan.record_ores(32, 4));
    assert_eq!(
        plan.missing_ores(),
        vec![(FAR_ORE_TUNGSTEN, 32), (FAR_ORE_URANIUM, 4)]
    );
    assert!(plan.record_ores(32, 4));
    plan.mark_cargo_port_built();
    plan.mark_returned_home();
    assert_eq!(plan.phase, VoyagePhase::Done);
}

#[test]
fn smart_endgame_rigs_and_particle_handoff_align() {
    let stations = era_rig_stations("智能");
    assert_eq!(stations, FACTORY_ERA7_STATIONS);
    assert!(stations.contains(&PARTICLE_COLLECTOR));

    let origin = BlockPos::new(-5_000_000_000_i64 as Coord, 80, 4_000_000_000_i64 as Coord);
    for &station in stations {
        assert!(is_rig_station(station));
        assert!(ENDGAME_RIG_SPECS.iter().any(|s| s.station == station));
        assert!(required_module_keys(station).contains(&"plant_control"));
        let placements = plan_rig_layout(station, origin).expect("plan rig layout");
        let mut used = BTreeSet::from([origin]);
        for p in placements {
            assert!(used.insert(p.pos), "{station} 配套坐标重叠 {:?}", p.pos);
        }
    }

    let mut endgame = EndgamePlan::new(origin);
    assert_eq!(endgame.phase, EndgamePhase::CollectParticles);
    endgame.record_particles(0);
    assert_eq!(endgame.phase, EndgamePhase::CollectParticles);
    endgame.record_particles(1);
    assert_eq!(endgame.phase, EndgamePhase::CompressCore);
}
