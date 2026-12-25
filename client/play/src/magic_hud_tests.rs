//! `magic_hud` 只读快照汇总与通关弹窗幂等性单元测试。

use crate::magic_hud::{MagicHudState, MagicWarpSeverity};
use mw_mod_magic::{
    evaluate_magic_victory, MagicVictoryInput, MagicVictoryState, WarpGuard,
    VICTORY_HIGH_RITUAL_COUNT, VICTORY_LIFE_CORE_TIER, VICTORY_MIN_MILESTONES,
    VICTORY_MIN_SURVEYED_ZONES, WARP_STOP_AT, WARP_WARN_AT,
};

#[test]
fn mirrors_warp_guard_thresholds_and_low_field() {
    let mut hud = MagicHudState::default();
    assert!(!hud.active());
    hud.apply_field_pct(24);
    assert!(hud.active());
    assert!(hud.field_low());
    hud.apply_field_pct(25);
    assert!(!hud.field_low());

    let mut guard = WarpGuard::new();
    hud.apply_warp_view(&guard.view());
    assert_eq!(hud.warp_severity, MagicWarpSeverity::Normal);

    guard.finish_started(WARP_WARN_AT, true, 0).expect("warn");
    hud.apply_warp_view(&guard.view());
    assert_eq!(hud.warp_severity, MagicWarpSeverity::Warn);
    assert!(hud.warp_can_start);

    guard
        .finish_started(WARP_STOP_AT - WARP_WARN_AT, true, 0)
        .expect("stop");
    hud.apply_warp_view(&guard.view());
    assert_eq!(hud.warp_severity, MagicWarpSeverity::Stop);
    assert!(!hud.warp_can_start);
}

#[test]
fn victory_popup_fires_once_and_respects_seeded_flag() {
    let mut hud = MagicHudState::default();
    let input = MagicVictoryInput {
        core_research_done: 7,
        core_research_total: 7,
        surveyed_zones: VICTORY_MIN_SURVEYED_ZONES,
        crystal_infused: true,
        life_core_tier: VICTORY_LIFE_CORE_TIER,
        high_rituals_done: VICTORY_HIGH_RITUAL_COUNT,
        stable_run_done: true,
        milestones_done: VICTORY_MIN_MILESTONES,
    };
    let report = evaluate_magic_victory(&input);
    let mut vstate = MagicVictoryState::default();
    let _ = vstate.observe(&report, 95_000);
    let snap = vstate.snapshot(report);

    assert!(hud.apply_victory_snapshot(&snap, &input));
    let summary = hud.take_victory_popup().expect("popup once");
    assert_eq!(summary.settled_at_ms, 95_000);
    assert_eq!(summary.completed_count, 5);
    assert_eq!(hud.take_victory_popup(), None);
    assert!(!hud.apply_victory_snapshot(&snap, &input));

    let mut seeded = MagicHudState::default();
    seeded.seed_victory_shown(true);
    assert!(!seeded.apply_victory_snapshot(&snap, &input));
    assert_eq!(seeded.take_victory_popup(), None);
}
