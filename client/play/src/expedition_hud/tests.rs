//! 废城探险只读 HUD 状态单元测试。

use super::*;

fn sample_snap(stop: ExpeditionStopReason, achieved: bool) -> ExpeditionSnapshotInput {
    ExpeditionSnapshotInput {
        lighting: ExpeditionOrderSnapshot {
            complete: achieved,
            revision: 3,
            rows: vec![
                ExpeditionOrderItem {
                    item: "gear".into(),
                    delivered: if achieved { 3 } else { 2 },
                    total: 3,
                },
                ExpeditionOrderItem {
                    item: "cable".into(),
                    delivered: 4,
                    total: 4,
                },
            ],
            contributor_count: 1,
        },
        drainage: ExpeditionOrderSnapshot {
            complete: achieved,
            revision: 2,
            rows: vec![ExpeditionOrderItem {
                item: "iron_plate".into(),
                delivered: if achieved { 4 } else { 1 },
                total: 4,
            }],
            contributor_count: 1,
        },
        lift: ExpeditionOrderSnapshot::default(),
        power: ExpeditionPowerSnapshot {
            grid_powered: !matches!(stop, ExpeditionStopReason::NoPower),
            capacity_w: 30,
            priority: ExpeditionPowerPriority::PumpFirst,
            lamp_on: true,
            pump_on: achieved,
            lift_on: false,
            pump_shortfall_w: 0,
            lift_shortfall_w: if matches!(stop, ExpeditionStopReason::PowerShortage) {
                10
            } else {
                0
            },
            water_ml: if achieved { 300_000 } else { 900_000 },
            dry_ml: 300_000,
            pumped_ml: if achieved { 900_000 } else { 300_000 },
            tank_full: matches!(stop, ExpeditionStopReason::TankFull),
        },
        service: ExpeditionServiceSnapshot {
            usable_on_hand: 2,
            reserved: 0,
            in_production: 1,
            in_transit: 2,
            open_requested: 0,
            gap: 1,
            out_of_filter: matches!(stop, ExpeditionStopReason::OutOfFilter),
            stable_cycles: if achieved { 3 } else { 1 },
            required_cycles: 3,
        },
        current_stop: stop,
        report: Some(ExpeditionReportSnapshot {
            from_ms: 0,
            to_ms: 120_000,
            longest_stop: stop,
            longest_stop_ms: 30_000,
            delivered_total: 7,
            in_transit: 2,
            shortfall: 1,
            event_count: 4,
        }),
        victory_achieved: achieved,
        achieved_at_ms: achieved.then_some(180_000),
    }
}

#[test]
fn victory_popup_fires_once_and_ignores_repeated_snapshots() {
    let mut st = ExpeditionHudState::default();
    assert!(!st.active());
    assert!(!st.apply_snapshot(sample_snap(ExpeditionStopReason::MissingParts, false)));
    assert!(st.active());
    assert_eq!(st.delivered_total(), 7);
    assert_eq!(st.total_missing_parts(), 4);

    assert!(st.apply_snapshot(sample_snap(ExpeditionStopReason::None, true)));
    let summary = st.take_victory_popup().expect("first victory popup");
    assert_eq!(summary.achieved_at_ms, 180_000);
    assert_eq!(summary.delivered_total, 11);
    assert_eq!(summary.pumped_ml, 900_000);
    assert_eq!(summary.stable_cycles, 3);

    assert_eq!(st.take_victory_popup(), None);
    assert!(!st.apply_snapshot(sample_snap(ExpeditionStopReason::None, true)));
}

#[test]
fn seeded_victory_shown_suppresses_reopen_popup() {
    let mut st = ExpeditionHudState::default();
    st.seed_victory_shown(true);
    assert!(!st.apply_snapshot(sample_snap(ExpeditionStopReason::None, true)));
    assert_eq!(st.take_victory_popup(), None);
}

#[test]
fn toggle_collapsed_flips_state() {
    let mut st = ExpeditionHudState::default();
    assert!(!st.collapsed);
    assert!(st.toggle_collapsed());
    assert!(st.collapsed);
    assert!(!st.toggle_collapsed());
    assert!(!st.collapsed);
    st.set_collapsed(true);
    assert!(st.collapsed);
}
