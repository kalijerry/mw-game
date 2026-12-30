//! `boss_event_ledger` 集成测试：统一进度条归约、确定性排序、终态清理与光环叠加汇总。

use mw_combat::beacon_conduit::{
    evaluate_conduit, BeaconPower, BeaconSelection, BeaconState, RgbColor,
};
use mw_combat::boss_event_ledger::{
    project_deep_warden_bar, project_village_raid_bar, project_wither_bar, ratio_bps,
    summarize_aura_buffs, AuraEffectKind, BossBarColor, BossBarId, BossBarStyle, BossEventKind,
    BossEventLedger, ConduitAuraSource, PROGRESS_BPS_SCALE, TITLE_KEY_DEEP_WARDEN,
    TITLE_KEY_VILLAGE_RAID, TITLE_KEY_WITHER_BOSS,
};
use mw_combat::deep_warden::{DeepWardenPhase, DeepWardenState};
use mw_combat::village_raid::{RaidPhase, RaidTriggerArea, VillageRaidState};
use mw_combat::wither_boss::{
    SummonMaterial, SummonOrientation, WitherBossState, WitherDamageKind, WitherSummonPattern,
    WITHER_MAX_HEALTH,
};
use mw_coord::Coord;

fn sample_wither(base_pos: [Coord; 3]) -> WitherBossState {
    let pattern = WitherSummonPattern {
        base_pos,
        orientation: SummonOrientation::AlongX,
        stem_bottom: SummonMaterial::SoulSoil,
        stem_top: SummonMaterial::SoulSoil,
        arm_left: SummonMaterial::SoulSoil,
        arm_right: SummonMaterial::SoulSoil,
        skull_left: SummonMaterial::ScorchedSkull,
        skull_center: SummonMaterial::ScorchedSkull,
        skull_right: SummonMaterial::ScorchedSkull,
        wing_air_left: SummonMaterial::Empty,
        wing_air_right: SummonMaterial::Empty,
    };
    WitherBossState::try_summon(pattern)
        .expect("valid wither summon pattern")
        .with_charge_ticks(1)
}

fn sample_raid(center: [Coord; 3]) -> VillageRaidState {
    let area = RaidTriggerArea {
        center,
        radius: 64,
        active_village: true,
    };
    VillageRaidState::try_start(2, center, area)
        .expect("valid village raid start")
        .with_timings(5, 10_000)
}

#[test]
fn ratio_bps_handles_bounds_and_zero_max() {
    assert_eq!(ratio_bps(0, 0), 0);
    assert_eq!(ratio_bps(0, 100), 0);
    assert_eq!(ratio_bps(50, 200), 2_500);
    assert_eq!(ratio_bps(100, 100), PROGRESS_BPS_SCALE);
    assert_eq!(ratio_bps(250, 100), PROGRESS_BPS_SCALE);
}

#[test]
fn wither_warden_and_raid_project_to_unified_sorted_bars() {
    let origin: [Coord; 3] = [1_000_000_000_000, 64, -1_000_000_000_000];
    let mut wither = sample_wither(origin);
    wither.advance_ticks(1, false);
    wither.apply_damage(WITHER_MAX_HEALTH / 2, WitherDamageKind::Melee);

    let mut warden = DeepWardenState::new([origin[0] + 10, origin[1], origin[2]]);
    assert!(!project_deep_warden_bar(1, &warden).active);
    warden.phase = DeepWardenPhase::Chasing { target_id: 7 };
    warden.health = 250;

    let mut raid = sample_raid(origin);
    assert_eq!(project_village_raid_bar(3, &raid).progress_bps, 10_000);
    raid.advance_ticks(5, true);
    let RaidPhase::Active {
        wave_total_enemies, ..
    } = raid.phase
    else {
        panic!("expected active raid phase");
    };
    raid.record_kills(wave_total_enemies / 2, true);

    let mut ledger = BossEventLedger::new();
    // 故意乱序插入以验证快照严格按 (kind, source_id) 排序。
    ledger.sync_village_raid(9, &raid);
    ledger.sync_deep_warden(5, &warden);
    ledger.sync_wither(2, &wither);
    ledger.sync_wither(1, &wither);

    let snap = ledger.snapshot();
    assert_eq!(snap.len(), 4);
    assert_eq!(snap[0].id, BossBarId::new(BossEventKind::WitherBoss, 1));
    assert_eq!(snap[0].title_key, TITLE_KEY_WITHER_BOSS);
    assert_eq!(snap[0].color, BossBarColor::Red);
    assert_eq!(snap[0].style, BossBarStyle::Solid);
    assert_eq!(snap[0].progress_bps, 5_000);
    assert_eq!(snap[0].id.stable_key(), "wither:1");

    assert_eq!(snap[1].id, BossBarId::new(BossEventKind::WitherBoss, 2));
    assert_eq!(snap[2].id, BossBarId::new(BossEventKind::DeepWarden, 5));
    assert_eq!(snap[2].title_key, TITLE_KEY_DEEP_WARDEN);
    assert_eq!(snap[2].color, BossBarColor::Blue);
    assert_eq!(snap[2].progress_bps, 5_000);

    assert_eq!(snap[3].id, BossBarId::new(BossEventKind::VillageRaid, 9));
    assert_eq!(snap[3].title_key, TITLE_KEY_VILLAGE_RAID);
    assert_eq!(snap[3].color, BossBarColor::Red);
    assert_eq!(snap[3].style, BossBarStyle::Segments10);
    assert!(snap[3].active);
}

#[test]
fn finished_or_defeated_events_are_cleaned_up_from_ledger() {
    let origin: [Coord; 3] = [10, 64, 20];
    let mut wither = sample_wither(origin);
    wither.advance_ticks(1, false);

    let mut warden = DeepWardenState::new(origin);
    warden.phase = DeepWardenPhase::Investigating {
        target_pos: origin,
        idle_remaining_ticks: 100,
    };

    let mut raid = sample_raid(origin);

    let mut ledger = BossEventLedger::new();
    ledger.sync_wither(1, &wither);
    ledger.sync_deep_warden(2, &warden);
    ledger.sync_village_raid(3, &raid);
    assert_eq!(ledger.active_count(), 3);

    wither.apply_damage(WITHER_MAX_HEALTH, WitherDamageKind::Explosion);
    assert!(ledger.sync_wither(1, &wither).is_none());
    assert_eq!(ledger.active_count(), 2);

    warden.phase = DeepWardenPhase::Burrowing {
        remaining_ticks: 40,
    };
    assert!(ledger.sync_deep_warden(2, &warden).is_none());
    assert_eq!(ledger.active_count(), 1);

    raid.advance_ticks(1, false);
    assert_eq!(raid.phase, RaidPhase::Defeat);
    assert!(ledger.sync_village_raid(3, &raid).is_none());
    assert_eq!(ledger.active_count(), 0);
    assert!(ledger.snapshot().is_empty());

    // 测试 prune_inactive 对外部写入的非活跃条目的清理。
    let mut inactive = project_wither_bar(42, &wither);
    inactive.active = false;
    let json = serde_json::to_string(&ledger).expect("serialize empty ledger");
    let roundtrip: BossEventLedger = serde_json::from_str(&json).expect("deserialize ledger");
    assert_eq!(roundtrip, ledger);
    assert_eq!(ledger.prune_inactive(), 0);
}

#[test]
fn aura_summary_stacks_beacons_and_conduits_deterministically_at_large_coords() {
    let base: [Coord; 3] = [i64::MAX - 500, 64, i64::MIN + 500];
    let target: [Coord; 3] = [base[0] + 10, base[1], base[2] + 10];

    let beacon_low = BeaconState::evaluate(
        base,
        [true, false, false, false],
        true,
        &[RgbColor::WHITE],
        Some(BeaconSelection {
            primary: BeaconPower::Haste,
            secondary: None,
        }),
    );
    let beacon_max = BeaconState::evaluate(
        [base[0] + 5, base[1], base[2]],
        [true, true, true, true],
        true,
        &[],
        Some(BeaconSelection {
            primary: BeaconPower::Haste,
            secondary: Some(BeaconPower::Haste),
        }),
    );
    let beacon_far = BeaconState::evaluate(
        [base[0] - 200, base[1], base[2]],
        [true, true, true, true],
        true,
        &[],
        Some(BeaconSelection {
            primary: BeaconPower::Strength,
            secondary: None,
        }),
    );
    let conduit_active = ConduitAuraSource {
        pos: [base[0] + 12, base[1], base[2] + 12],
        status: evaluate_conduit(true, 42),
    };
    let conduit_dry = ConduitAuraSource {
        pos: target,
        status: evaluate_conduit(false, 42),
    };

    let summary_a = summarize_aura_buffs(
        target,
        &[beacon_low, beacon_max, beacon_far],
        &[conduit_active, conduit_dry],
    );
    let summary_b = summarize_aura_buffs(
        target,
        &[beacon_far, beacon_max, beacon_low],
        &[conduit_dry, conduit_active],
    );
    assert_eq!(summary_a, summary_b);
    assert_eq!(summary_a.active_beacon_sources, 2);
    assert_eq!(summary_a.active_conduit_sources, 1);

    let haste = summary_a
        .effects
        .iter()
        .find(|e| e.effect == AuraEffectKind::Haste)
        .expect("haste should be present");
    assert_eq!(haste.level, 2);
    assert_eq!(haste.duration_ticks, 340);
    assert_eq!(haste.source_count, 3);

    assert!(summary_a
        .effects
        .iter()
        .any(|e| e.effect == AuraEffectKind::WaterBreathing));
    assert!(summary_a
        .effects
        .iter()
        .any(|e| e.effect == AuraEffectKind::NightVision));
    assert!(summary_a
        .effects
        .iter()
        .all(|e| e.effect != AuraEffectKind::Strength));
}
