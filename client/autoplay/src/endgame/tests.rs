use super::notice::victory_since;
use super::voyage::{first_voyage_finished, first_voyage_state, FirstVoyage};
use super::*;
use std::collections::BTreeSet;

#[test]
fn endgame_site_layout_and_power_line_are_consistent() {
    let origin = BlockPos::new(-10_000_000_000_i64, 68, 25_000_000_000_i64);
    let layout = EndgamePlan::site_layout(origin);
    assert_eq!(layout.len(), 4);
    let unique: BTreeSet<_> = layout.iter().map(|(_, p)| *p).collect();
    assert_eq!(unique.len(), 4);
    let keys: Vec<_> = layout.iter().map(|(k, _)| *k).collect();
    assert_eq!(
        keys,
        vec![
            PARTICLE_COLLECTOR,
            DENSE_COMPRESSOR,
            STAR_FUEL_SYNTHESIZER,
            WARP_GATE_CORE
        ]
    );
    assert_eq!(
        EndgamePlan::power_line(),
        vec![
            "cable_t5",
            "transformer_t5",
            "cable_t4",
            "transformer_t4",
            "cable_t3",
            "transformer_t3",
            "cable_t2",
            "generator_t2"
        ]
    );
}

#[test]
fn endgame_state_machine_requires_tier_five_sectors_fuel_and_ten_seconds() {
    let gate = BlockPos::new(1_000_000_000, 64, -1_000_000_000);
    let mut plan = EndgamePlan::new(gate);
    assert_eq!(plan.phase, EndgamePhase::CollectParticles);

    plan.record_particles(1);
    assert_eq!(plan.phase, EndgamePhase::CompressCore);
    plan.record_dense_core(1);
    assert_eq!(plan.phase, EndgamePhase::SynthesizeFuel);
    plan.record_fuel(9);
    assert_eq!(plan.phase, EndgamePhase::SynthesizeFuel);
    plan.record_fuel(1);
    assert_eq!(plan.phase, EndgamePhase::CraftSectors);
    plan.mark_sectors_ready();
    assert_eq!(plan.phase, EndgamePhase::PlaceWarpGate);
    plan.mark_gate_placed(gate);
    assert_eq!(plan.phase, EndgamePhase::WireTierFivePower);

    // 四档供电不能进入装料与充能阶段。
    plan.set_grid_tier(4);
    assert_eq!(plan.phase, EndgamePhase::WireTierFivePower);
    plan.set_grid_tier(5);
    assert_eq!(plan.phase, EndgamePhase::LoadGate);
    assert_eq!(plan.missing_gate_loads().len(), 4);

    for sector in WARP_SECTORS {
        for _ in 0..SECTORS_EACH {
            assert!(plan.load_sector(sector));
        }
    }
    assert!(!plan.load_sector("unknown_sector"));
    assert_eq!(plan.phase, EndgamePhase::LoadGate);
    plan.load_fuel(WARP_FUEL_REQUIRED);
    assert!(plan.missing_gate_loads().is_empty());
    assert_eq!(plan.phase, EndgamePhase::ChargeGate);

    // 充能中途降档时进度冻结且不会误判胜利。
    assert!(!plan.advance_charge(4_000, 4_000));
    assert_eq!(plan.charge_ms, 4_000);
    plan.set_grid_tier(4);
    assert!(!plan.advance_charge(10_000, 14_000));
    assert_eq!(plan.charge_ms, 4_000);
    assert!(!plan.is_victory());

    // 恢复五档供电后补满余下时间即触发通关。
    plan.set_grid_tier(5);
    assert!(plan.advance_charge(WARP_CHARGE_MS - 4_000, 165_000));
    assert!(plan.is_victory());
    assert_eq!(plan.victory_at_ms, Some(165_000));
}

#[test]
fn parses_factory_victory_notice_format() {
    assert_eq!(
        parse_factory_victory_notice("factory_victory:12345:warp_gate,star_forge"),
        Some((
            12_345,
            vec!["warp_gate".to_owned(), "star_forge".to_owned()]
        ))
    );
    assert_eq!(parse_factory_victory_notice("other:123:x"), None);
    assert_eq!(parse_factory_victory_notice("factory_victory:bad:x"), None);
}

#[test]
fn ignition_requires_a_new_warp_medal_notice() {
    let mut told = vec![String::from("factory_victory:12:base:medal_warp_gate")];
    let first = told.len();
    assert_eq!(victory_since(&told, first), Ok(None));
    told.push("factory_victory:23:other".into());
    told.push("factory_victory:bad:base:medal_warp_gate".into());
    assert_eq!(victory_since(&told, first), Ok(None));
    told.push("factory_victory:456:other,base:medal_warp_gate".into());
    assert_eq!(victory_since(&told, first), Ok(Some(456)));
    told.push("factory_victory:456:base:medal_warp_gate".into());
    assert!(victory_since(&told, first).is_err());
}

#[test]
fn voyage_uses_the_current_gate_and_a_new_quest_round() {
    assert!(first_voyage_state(&[], 0, false).is_err());
    assert!(first_voyage_state(&[1], 0, false).is_err());
    assert!(first_voyage_state(&[0], 1, false).is_err());
    assert_eq!(first_voyage_state(&[0], 0, false), Ok(FirstVoyage::Load));
    assert_eq!(first_voyage_state(&[0], 0, true), Ok(FirstVoyage::Underway));

    assert!(!first_voyage_finished(&[0], 0));
    assert!(!first_voyage_finished(&[1], 0));
    assert!(!first_voyage_finished(&[0], 1));
    assert!(first_voyage_finished(&[1], 1));
}

#[test]
fn first_voyage_matches_quest_and_contract_constants() {
    assert_eq!(VOYAGE_FUEL_REQUIRED, 1);
    assert_eq!(VOYAGE_DURATION_MS, 60_000);
    assert_eq!(
        VOYAGE_CONTRACT_0,
        &[("plate_steel", 64), ("profile_aluminum", 32)]
    );
    let raw = include_str!("../../../../crates/mw-packs/data/quests/endgame/08-beyond-gate.json");
    let layer: serde_json::Value = serde_json::from_str(raw).expect("08-beyond-gate.json 可解析");
    let quest = layer["quests"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|q| q["id"] == VOYAGE_QUEST)
        .expect("应包含 endgame:voyage 任务");
    let reqs = quest["requires"].as_array().expect("应有 requires");
    assert!(reqs.iter().any(|r| r == "endgame:ignite"));
    let has_signal = quest["tasks"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|t| t["type"] == "signal" && t["key"] == VOYAGE_SIGNAL && t["count"] == 1);
    assert!(has_signal, "{VOYAGE_QUEST} 应监听 {VOYAGE_SIGNAL} ×1");
}
