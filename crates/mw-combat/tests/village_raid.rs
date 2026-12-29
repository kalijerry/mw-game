use mw_combat::{
    apply_trade_discount, can_trigger_village_raid, ominous_bottle_to_omen, total_waves_for_omen,
    village_hero_reward, wave_spec_for, within_village_boundary, RaidPhase, RaidStepEvent,
    RaidTriggerArea, RaiderArchetype, VillageRaidState, DEFAULT_RAID_PREPARE_TICKS,
    DEFAULT_RAID_TRIGGER_RADIUS, DISCOUNT_BPS_SCALE, MAX_DISCOUNT_BPS,
    VILLAGE_HERO_BASE_DURATION_TICKS,
};
use mw_coord::Coord;

fn area_at(center: [Coord; 3], radius: u64) -> RaidTriggerArea {
    RaidTriggerArea {
        center,
        radius,
        active_village: true,
    }
}

#[test]
fn omen_levels_and_wave_scaling() {
    assert_eq!(ominous_bottle_to_omen(0), None);
    assert_eq!(ominous_bottle_to_omen(6), None);
    for level in 1..=5 {
        assert_eq!(ominous_bottle_to_omen(level), Some(level));
    }

    assert_eq!(total_waves_for_omen(1), 3);
    assert_eq!(total_waves_for_omen(2), 3);
    assert_eq!(total_waves_for_omen(3), 5);
    assert_eq!(total_waves_for_omen(4), 5);
    assert_eq!(total_waves_for_omen(5), 7);

    assert_eq!(wave_spec_for(1, 0), None);
    assert_eq!(wave_spec_for(1, 4), None);

    let wave3_lv1 = wave_spec_for(1, 3).expect("wave 3 for omen 1");
    let wave3_lv5 = wave_spec_for(5, 3).expect("wave 3 for omen 5");
    assert!(wave3_lv1.total_enemies() > 0);
    assert!(wave3_lv5.beast_weight > wave3_lv1.beast_weight);

    let wave7_lv5 = wave_spec_for(5, 7).expect("wave 7 for omen 5");
    assert!(wave7_lv5.boss_weight > 0);
    assert!(wave7_lv5.beast_weight > 0);
    assert!(wave7_lv5
        .members
        .iter()
        .any(|m| m.archetype == RaiderArchetype::Caller));
    assert!(wave7_lv5
        .members
        .iter()
        .any(|m| m.archetype == RaiderArchetype::Charger));
}

#[test]
fn trigger_boundary_and_extreme_coord_overflow_safety() {
    let center: [Coord; 3] = [100, 64, -200];
    let area = area_at(center, DEFAULT_RAID_TRIGGER_RADIUS);
    let edge_in: [Coord; 3] = [164, 64, -200];
    let edge_out: [Coord; 3] = [165, 64, -200];

    assert!(within_village_boundary(
        edge_in,
        center,
        DEFAULT_RAID_TRIGGER_RADIUS
    ));
    assert!(!within_village_boundary(
        edge_out,
        center,
        DEFAULT_RAID_TRIGGER_RADIUS
    ));
    assert_eq!(can_trigger_village_raid(3, edge_in, area), Some(3));
    assert_eq!(can_trigger_village_raid(3, edge_out, area), None);
    assert_eq!(can_trigger_village_raid(0, center, area), None);

    let inactive = RaidTriggerArea {
        center,
        radius: DEFAULT_RAID_TRIGGER_RADIUS,
        active_village: false,
    };
    assert_eq!(can_trigger_village_raid(5, center, inactive), None);

    // 极端 64 位 Coord::MIN / Coord::MAX 跨界防溢出
    let min_pos: [Coord; 3] = [Coord::MIN, Coord::MIN, Coord::MIN];
    let max_pos: [Coord; 3] = [Coord::MAX, Coord::MAX, Coord::MAX];
    assert!(within_village_boundary(min_pos, min_pos, 0));
    assert!(!within_village_boundary(
        min_pos,
        max_pos,
        DEFAULT_RAID_TRIGGER_RADIUS
    ));
    assert!(!within_village_boundary(min_pos, max_pos, u64::MAX));
    assert!(within_village_boundary(
        [Coord::MIN, 0, 0],
        [Coord::MIN.saturating_add(10), 0, 0],
        10
    ));
    assert!(!within_village_boundary(
        [Coord::MIN, 0, 0],
        [Coord::MIN.saturating_add(11), 0, 0],
        10
    ));
}

#[test]
fn full_victory_flow_and_progress_bar() {
    let area = area_at([0, 64, 0], 48);
    let mut state = VillageRaidState::try_start(1, [10, 64, 0], area)
        .expect("raid should start")
        .with_timings(10, 5_000);

    assert_eq!(state.total_waves, 3);
    assert_eq!(state.progress_permille(), 1_000);
    assert_eq!(state.record_kills(1, true), RaidStepEvent::None);

    // 备战未结束
    assert_eq!(state.advance_ticks(5, true), RaidStepEvent::None);
    assert!(matches!(
        state.phase,
        RaidPhase::Preparing {
            prepare_remaining_ticks: 5
        }
    ));

    // 第 1–3 波依次开战并击杀清空
    let mut reward_seen = None;
    for wave in 1..=3u8 {
        let started = state.advance_ticks(5, true);
        let expected_total = wave_spec_for(1, wave).expect("wave spec").total_enemies();
        assert_eq!(
            started,
            RaidStepEvent::WaveStarted {
                wave,
                total_enemies: expected_total
            }
        );

        assert_eq!(state.record_kills(1, true), RaidStepEvent::None);
        assert!(state.progress_permille() < 1_000);

        let cleared = state.record_kills(expected_total, true);
        if wave < 3 {
            assert_eq!(
                cleared,
                RaidStepEvent::WaveCleared {
                    cleared_wave: wave,
                    next_wave: wave + 1
                }
            );
            // 提前备战 5 刻以对齐循环顶部 advance_ticks(5)
            assert_eq!(state.advance_ticks(5, true), RaidStepEvent::None);
        } else {
            assert!(matches!(cleared, RaidStepEvent::Victory(_)));
            if let RaidStepEvent::Victory(r) = cleared {
                reward_seen = Some(r);
            }
        }
    }

    let reward = reward_seen.expect("victory reward");
    assert_eq!(reward, village_hero_reward(1));
    assert_eq!(reward.level, 1);
    assert_eq!(reward.duration_ticks, VILLAGE_HERO_BASE_DURATION_TICKS);
    assert!(reward.grant_occupation_gift);
    assert!(state.is_finished());
    assert_eq!(state.progress_permille(), 0);
    assert_eq!(state.advance_ticks(100, true), RaidStepEvent::None);
}

#[test]
fn defeat_when_village_falls_and_expire_on_timeout() {
    let area = area_at([50, 64, -50], 64);
    let mut defeat_state = VillageRaidState::try_start(2, [50, 64, -50], area)
        .expect("raid start")
        .with_timings(DEFAULT_RAID_PREPARE_TICKS, 2_000);
    assert_eq!(defeat_state.advance_ticks(10, false), RaidStepEvent::Defeat);
    assert_eq!(defeat_state.phase, RaidPhase::Defeat);
    assert!(defeat_state.is_finished());
    assert_eq!(defeat_state.record_kills(5, true), RaidStepEvent::None);

    let mut expire_state = VillageRaidState::try_start(4, [50, 64, -50], area)
        .expect("raid start")
        .with_timings(10, 100);
    assert_eq!(
        expire_state.advance_ticks(10, true),
        RaidStepEvent::WaveStarted {
            wave: 1,
            total_enemies: 4
        }
    );
    assert_eq!(expire_state.advance_ticks(90, true), RaidStepEvent::Expired);
    assert_eq!(expire_state.phase, RaidPhase::Expired);
    assert!(expire_state.is_finished());
}

#[test]
fn trade_discount_prevents_negative_price_and_overflow() {
    let r1 = village_hero_reward(1);
    let r5 = village_hero_reward(5);
    assert_eq!(r1.discount_bps, 3_000);
    assert_eq!(r5.discount_bps, MAX_DISCOUNT_BPS);

    assert_eq!(apply_trade_discount(0, r5.discount_bps), 0);
    assert_eq!(apply_trade_discount(100, 3_000), 70);
    assert_eq!(apply_trade_discount(100, 5_500), 45);
    // 超出万分比上限夹到 100%，正原价最低保留 1，绝不为负或归零
    assert_eq!(apply_trade_discount(10, u16::MAX), 1);
    assert_eq!(apply_trade_discount(1, DISCOUNT_BPS_SCALE as u16), 1);
    // 大额 u64::MAX 不溢出
    assert_eq!(apply_trade_discount(u64::MAX, 0), u64::MAX);
    assert!(apply_trade_discount(u64::MAX, r5.discount_bps) < u64::MAX);
}
