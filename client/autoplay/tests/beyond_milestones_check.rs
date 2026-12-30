//! 超越时代里程碑、跃迁门点火规划与首航任务链核查测试（Ref #6066）。

use std::collections::BTreeSet;

use mw_autoplay::endgame::{
    parse_factory_victory_notice, EndgamePhase, EndgamePlan, DENSE_COMPRESSOR,
    FACTORY_VICTORY_PREFIX, PARTICLE_COLLECTOR, SECTORS_EACH, STAR_CORE_FUEL,
    STAR_FUEL_SYNTHESIZER, VOYAGE_CONTRACT_0, VOYAGE_DURATION_MS, VOYAGE_FUEL_REQUIRED,
    VOYAGE_QUEST, VOYAGE_SIGNAL, WARP_CHARGE_MS, WARP_FUEL_REQUIRED, WARP_GATE_CORE,
    WARP_POWER_TIER, WARP_SECTORS,
};
use mw_autoplay::goals_factory::{
    era_rig_stations, needs_factory_vault_order, needs_far_voyage, FACTORY_ENDGAME_GOAL,
    FACTORY_ERA7_STATIONS, FACTORY_ERA_COUNT, FACTORY_GOALS,
};
use mw_autoplay::rigs::is_rig_station;
use mw_world::{BlockPos, Coord};
use serde_json::Value;

const GATE_QUESTS: &str =
    include_str!("../../../crates/mw-packs/data/quests/endgame/08-beyond-gate.json");
const SECTOR_QUESTS: &str =
    include_str!("../../../crates/mw-packs/data/quests/endgame/08-beyond-gatesector.json");
const FORGE_QUESTS: &str =
    include_str!("../../../crates/mw-packs/data/quests/endgame/08-beyond-forge.json");

fn load_quests(raw: &str) -> Vec<Value> {
    let layer: Value = serde_json::from_str(raw).expect("beyond quest json should parse");
    layer["quests"]
        .as_array()
        .expect("quest layer should contain quests array")
        .clone()
}

fn find_quest<'a>(quests: &'a [Value], id: &str) -> &'a Value {
    quests
        .iter()
        .find(|q| q["id"] == id)
        .unwrap_or_else(|| panic!("missing quest {id}"))
}

fn requires_contains(quest: &Value, dep: &str) -> bool {
    quest["requires"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|v| v == dep)
}

fn has_task(quest: &Value, task_type: &str, field: &str, target: &str, count: u64) -> bool {
    quest["tasks"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|t| t["type"] == task_type && t[field] == target && t["count"].as_u64() == Some(count))
}

#[test]
fn beyond_goals_slice_and_flags_align() {
    assert_eq!(FACTORY_ERA_COUNT, 8);
    let beyond: Vec<_> = FACTORY_GOALS.iter().filter(|g| g.era == "超越").collect();
    let names: Vec<_> = beyond.iter().map(|g| g.name).collect();
    assert_eq!(
        names,
        vec![
            "致密铁核",
            "星核燃料",
            "七档组件",
            "星熔合金",
            "各厂成品",
            "跃迁门扇区件",
            "跃迁门核心",
            FACTORY_ENDGAME_GOAL,
        ]
    );

    for goal in &beyond {
        assert!(
            goal.minutes > 0,
            "goal {} must have positive budget",
            goal.name
        );
        assert!(!goal.items.is_empty(), "goal {} must list items", goal.name);
        let mut seen = BTreeSet::new();
        for &(item, count) in goal.items {
            assert!(!item.is_empty(), "goal {} has empty item key", goal.name);
            assert!(count > 0, "goal {} item {item} has zero count", goal.name);
            assert!(
                seen.insert(item),
                "goal {} duplicates item key {item}",
                goal.name
            );
        }
    }

    assert!(!needs_factory_vault_order("超越", FACTORY_ENDGAME_GOAL));
    assert!(!needs_far_voyage("超越", FACTORY_ENDGAME_GOAL));

    let stations = era_rig_stations("超越");
    assert_eq!(stations, FACTORY_ERA7_STATIONS);
    for &station in stations {
        assert!(is_rig_station(station), "rig station missing: {station}");
    }
}

#[test]
fn beyond_endgame_plan_site_layout_and_64bit_coords() {
    let ox: Coord = 5_000_000_000_i64;
    let oy: Coord = 68_i64;
    let oz: Coord = -6_000_000_000_i64;
    let origin = BlockPos::new(ox, oy, oz);

    let layout = EndgamePlan::site_layout(origin);
    assert_eq!(layout.len(), 4);
    let keys: Vec<_> = layout.iter().map(|(k, _)| *k).collect();
    assert_eq!(
        keys,
        vec![
            PARTICLE_COLLECTOR,
            DENSE_COMPRESSOR,
            STAR_FUEL_SYNTHESIZER,
            WARP_GATE_CORE,
        ]
    );
    let positions: BTreeSet<_> = layout.iter().map(|(_, p)| *p).collect();
    assert_eq!(positions.len(), 4);
    for (_, pos) in layout {
        assert!((pos.x - origin.x).abs() <= 4);
        assert_eq!(pos.y, origin.y);
        assert!((pos.z - origin.z).abs() <= 4);
    }

    let power_line = EndgamePlan::power_line();
    assert!(power_line.contains(&"cable_t5"));
    assert!(power_line.contains(&"transformer_t5"));

    let mut plan = EndgamePlan::new(origin);
    assert_eq!(plan.phase, EndgamePhase::CollectParticles);
    plan.record_particles(1);
    assert_eq!(plan.phase, EndgamePhase::CompressCore);
    plan.record_dense_core(1);
    assert_eq!(plan.phase, EndgamePhase::SynthesizeFuel);
    plan.record_fuel(WARP_FUEL_REQUIRED);
    assert_eq!(plan.phase, EndgamePhase::CraftSectors);
    plan.mark_sectors_ready();
    assert_eq!(plan.phase, EndgamePhase::PlaceWarpGate);
    plan.mark_gate_placed(origin);
    assert_eq!(plan.phase, EndgamePhase::WireTierFivePower);

    plan.set_grid_tier(WARP_POWER_TIER - 1);
    assert_eq!(plan.phase, EndgamePhase::WireTierFivePower);
    plan.set_grid_tier(WARP_POWER_TIER);
    assert_eq!(plan.phase, EndgamePhase::LoadGate);

    for sector in WARP_SECTORS {
        for _ in 0..SECTORS_EACH {
            assert!(plan.load_sector(sector));
        }
    }
    plan.load_fuel(WARP_FUEL_REQUIRED);
    assert!(plan.missing_gate_loads().is_empty());
    assert_eq!(plan.phase, EndgamePhase::ChargeGate);
    assert!(plan.advance_charge(WARP_CHARGE_MS, 999_000));
    assert!(plan.is_victory());
    assert_eq!(plan.victory_at_ms, Some(999_000));
}

#[test]
fn beyond_victory_notice_and_first_voyage_contract() {
    assert_eq!(FACTORY_VICTORY_PREFIX, "factory_victory:");
    let sample = format!("{FACTORY_VICTORY_PREFIX}88000:base:medal_warp_gate");
    assert_eq!(
        parse_factory_victory_notice(&sample),
        Some((88_000, vec!["base:medal_warp_gate".to_owned()]))
    );
    assert_eq!(parse_factory_victory_notice("factory_victory:nan:x"), None);

    assert_eq!(VOYAGE_FUEL_REQUIRED, 1);
    assert_eq!(VOYAGE_DURATION_MS, 60_000);
    assert_eq!(
        VOYAGE_CONTRACT_0,
        &[("plate_steel", 64), ("profile_aluminum", 32)]
    );

    let fuel_goal = FACTORY_GOALS
        .iter()
        .find(|g| g.era == "超越" && g.name == "星核燃料")
        .expect("missing 星核燃料 goal");
    let fuel_count = fuel_goal
        .items
        .iter()
        .find(|&&(k, _)| k == STAR_CORE_FUEL)
        .map(|&(_, n)| n)
        .expect("missing star_core_fuel in goal");
    assert!(fuel_count >= WARP_FUEL_REQUIRED + 2);
}

#[test]
fn beyond_quest_gate_and_sector_chain_matches_goals() {
    let gate_quests = load_quests(GATE_QUESTS);
    let sector_quests = load_quests(SECTOR_QUESTS);
    let forge_quests = load_quests(FORGE_QUESTS);

    let fuel_synth = find_quest(&gate_quests, "endgame:fuel_synth");
    assert!(has_task(
        fuel_synth,
        "place",
        "block",
        STAR_FUEL_SYNTHESIZER,
        1
    ));

    let fuel = find_quest(&gate_quests, "endgame:fuel");
    assert!(requires_contains(fuel, "endgame:fuel_synth"));
    assert!(has_task(fuel, "have", "item", STAR_CORE_FUEL, 12));

    let gate_core = find_quest(&gate_quests, "endgame:gate_core");
    assert!(requires_contains(gate_core, "endgame:fuel"));
    assert!(has_task(gate_core, "place", "block", WARP_GATE_CORE, 1));

    assert!(has_task(
        find_quest(&gate_quests, "endgame:gate_crane"),
        "place",
        "block",
        "gate_crane",
        1
    ));
    assert!(has_task(
        find_quest(&gate_quests, "endgame:gate_chiller"),
        "place",
        "block",
        "gate_chiller",
        1
    ));
    assert!(has_task(
        find_quest(&gate_quests, "endgame:surge_bank"),
        "place",
        "block",
        "gate_surge_bank",
        1
    ));

    let gate_trial = find_quest(&gate_quests, "endgame:gate_trial");
    assert!(requires_contains(gate_trial, "endgame:calibrate"));
    assert!(requires_contains(gate_trial, "endgame:fuel"));
    assert!(has_task(gate_trial, "signal", "key", "gate:trial", 1));

    let ignite = find_quest(&gate_quests, "endgame:ignite");
    assert!(requires_contains(ignite, "endgame:gate_trial"));
    assert!(has_task(ignite, "signal", "key", "gate:ignited", 1));

    let voyage = find_quest(&gate_quests, VOYAGE_QUEST);
    assert!(requires_contains(voyage, "endgame:ignite"));
    assert!(has_task(voyage, "signal", "key", VOYAGE_SIGNAL, 1));

    let voyage_top = find_quest(&gate_quests, "endgame:voyage_top");
    assert!(requires_contains(voyage_top, VOYAGE_QUEST));
    assert!(has_task(voyage_top, "signal", "key", VOYAGE_SIGNAL, 8));

    let sector_map = [
        ("endgame:sector_bearing", WARP_SECTORS[0]),
        ("endgame:sector_power", WARP_SECTORS[1]),
        ("endgame:sector_control", WARP_SECTORS[2]),
    ];
    for (quest_id, item) in sector_map {
        let q = find_quest(&sector_quests, quest_id);
        assert!(has_task(q, "have", "item", item, 1), "{quest_id} -> {item}");
    }

    let stellar = find_quest(&forge_quests, "endgame:stellar");
    assert!(has_task(stellar, "have", "item", "stellar_alloy_ingot", 10));
}
