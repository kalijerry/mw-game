//! `network` 侧联机首领事件、信标/潮涌光环与村落劫掠契约集成测试。
//! 覆盖进度条同步、阶段切换与奖励结算、异常请求/编码拒收、步长无关确定性及 64 位 [`Coord`]。
//! 无墙钟、无线程、无文件 I/O、无 `unsafe`。

use mw_combat::{
    beacon_conduit::*, boss_beacon_codec::*, boss_event_ledger::*, deep_warden::*,
    deep_warden_codec::*, village_raid::*, village_raid_persist::*, wither_boss::*,
};
use mw_coord::Coord;

const FAR: [Coord; 3] = [1_i64 << 42, 64, -(1_i64 << 42)];

fn wither_pat(base_pos: [Coord; 3]) -> WitherSummonPattern {
    let s = SummonMaterial::SoulSoil;
    let k = SummonMaterial::ScorchedSkull;
    let e = SummonMaterial::Empty;
    WitherSummonPattern {
        base_pos,
        orientation: SummonOrientation::AlongX,
        stem_bottom: s,
        stem_top: s,
        arm_left: s,
        arm_right: s,
        skull_left: k,
        skull_center: k,
        skull_right: k,
        wing_air_left: e,
        wing_air_right: e,
    }
}

fn check_bad_codec<T: std::fmt::Debug>(enc: &[u8], dec: impl Fn(&[u8]) -> Result<T, String>) {
    let mut tail = enc.to_vec();
    tail.push(0);
    let mut ver = enc.to_vec();
    ver[0] = 99;
    assert!(dec(&enc[..enc.len() - 1]).is_err() && dec(&tail).is_err() && dec(&ver).is_err());
}

#[test]
fn wither_boss_summon_phases_determinism_codec_and_bar_sync() {
    use WitherDamageKind::{Arrow, Melee};
    use WitherStepEvent::{Defeated, EnteredArmoredCharge, None as EvNone};

    let mut bad = wither_pat(FAR);
    bad.wing_air_left = SummonMaterial::SoulSoil;
    assert!(WitherBossState::try_summon(bad).is_none());
    assert!(WitherBossState::try_summon(wither_pat([0, Coord::MAX, 0])).is_none());

    let mut w = WitherBossState::try_summon(wither_pat(FAR)).unwrap();
    w = w.with_charge_ticks(12);
    let mut step = w;
    assert!(w.is_invulnerable() && w.apply_damage(50, Melee) == EvNone);
    let ev_a = w.advance_ticks(12, true);
    let ev_b: Vec<_> = (0..4).flat_map(|_| step.advance_ticks(3, true)).collect();
    assert_eq!((w, ev_a.clone()), (step, ev_b));
    let top = [FAR[0], FAR[1] + 1, FAR[2]];
    assert!(matches!(
        ev_a.as_slice(),
        [WitherStepEvent::SpawnExplosionTriggered { center, .. }] if *center == top
    ));

    let mut ledger = BossEventLedger::new();
    let v = ledger.sync_wither(9, &w).unwrap();
    assert_eq!(
        (v.color, v.style),
        (BossBarColor::Purple, BossBarStyle::Solid)
    );
    assert_eq!(v.progress_bps, PROGRESS_BPS_SCALE);
    let half = WITHER_MAX_HEALTH - WITHER_ARMORED_THRESHOLD;
    assert_eq!(w.apply_damage(half, Melee), EnteredArmoredCharge);
    let hp = w.health;
    assert!(w.is_arrow_shielded() && w.apply_damage(40, Arrow) == EvNone && w.health == hp);
    let arm = ledger.sync_wither(9, &w).unwrap();
    assert_eq!((arm.color, arm.progress_bps), (BossBarColor::Red, 5_000));

    let enc = encode_wither_boss_state(&w);
    assert_eq!(decode_wither_boss_state(&enc), Ok(w));
    check_bad_codec(&enc, decode_wither_boss_state);
    let drop = Defeated {
        star_core_drops: WITHER_STAR_CORE_DROP_COUNT,
    };
    assert_eq!(w.apply_damage(WITHER_MAX_HEALTH, Melee), drop);
    assert_eq!(w.apply_damage(10, Melee), EvNone);
    assert!(matches!(w.phase, WitherPhase::Defeated));
    let id = BossBarId::new(BossEventKind::WitherBoss, 9);
    assert!(ledger.sync_wither(9, &w).is_none() && ledger.get(id).is_none());
}

#[test]
fn deep_warden_shriek_sonic_determinism_codec_and_bar_sync() {
    use DeepWardenEvent::{Defeated, SonicBlastFired, StartedEmerging, StartedSonicCharge};
    use DeepWardenVibrationKind::{Projectile, ShriekTrigger};

    let mut dw = DeepWardenState::new(FAR);
    let near = [FAR[0] + 4, FAR[1], FAR[2] + 3];
    let far = [FAR[0] + 100, FAR[1], FAR[2]];
    let shriek = VibrationEvent {
        source_id: 7,
        pos: near,
        kind: ShriekTrigger,
        occluded: false,
    };
    for _ in 0..3 {
        assert!(!dw.record_shriek(shriek).contains(&StartedEmerging));
    }
    assert!(dw.record_shriek(shriek).contains(&StartedEmerging));

    let mut step = dw.clone();
    let t = u64::from(DEEP_WARDEN_EMERGE_TICKS);
    let ev_a = dw.advance_ticks(t);
    let ev_b: Vec<_> = (0..2).flat_map(|_| step.advance_ticks(t / 2)).collect();
    assert_eq!((&dw, ev_a), (&step, ev_b));
    assert!(dw.is_in_darkness_aura(near) && !dw.is_in_darkness_aura(far));

    let occ = VibrationEvent {
        source_id: 8,
        pos: near,
        kind: Projectile,
        occluded: true,
    };
    assert!(dw.on_vibration(occ).is_empty() && dw.anger_for(8) == 0);
    let loud = VibrationEvent {
        occluded: false,
        ..occ
    };
    (0..3).for_each(|_| drop(dw.on_vibration(loud)));
    assert!(matches!(
        dw.phase,
        DeepWardenPhase::Chasing { target_id: 8 }
    ));
    assert!(dw.try_start_sonic_charge(far).is_none());
    assert_eq!(
        dw.try_start_sonic_charge(near),
        Some(StartedSonicCharge { target_id: 8 })
    );
    let sonic = dw.advance_ticks(u64::from(DEEP_WARDEN_SONIC_CHARGE_TICKS));
    assert!(sonic.iter().any(|e| matches!(e, SonicBlastFired(_))));
    assert_eq!(dw.sonic_cooldown_ticks, DEEP_WARDEN_SONIC_COOLDOWN_TICKS);
    assert!(dw.try_start_sonic_charge(near).is_none());

    let enc = encode_deep_warden_state(&dw);
    assert_eq!(decode_deep_warden_state(&enc), Ok(dw.clone()));
    check_bad_codec(&enc, decode_deep_warden_state);
    let mut ledger = BossEventLedger::new();
    let bar = ledger.sync_deep_warden(3, &dw).unwrap();
    assert_eq!(
        (bar.color, bar.progress_bps),
        (BossBarColor::Blue, PROGRESS_BPS_SCALE)
    );
    assert_eq!(
        dw.apply_damage(DEEP_WARDEN_MAX_HEALTH, Some((8, near))),
        vec![Defeated]
    );
    assert!(ledger.sync_deep_warden(3, &dw).is_none());
}

#[test]
fn beacon_conduit_far_coord_aura_merge_and_codec() {
    let glass = [RgbColor::new(200, 40, 20), RgbColor::new(40, 120, 220)];
    assert_eq!(mix_beam_color(&glass), RgbColor::new(120, 80, 120));
    assert!(!BeaconState::evaluate(FAR, [true; 4], false, &glass, None).is_active());

    let sel = BeaconSelection {
        primary: BeaconPower::Haste,
        secondary: Some(BeaconPower::Haste),
    };
    let beacon = BeaconState::evaluate(FAR, [true; 4], true, &glass, Some(sel));
    let (p, s) = beacon.active_buffs();
    assert_eq!(p.map(|b| (b.power, b.level)), Some((BeaconPower::Haste, 2)));
    assert!(s.is_none());

    assert!(!evaluate_conduit(false, CONDUIT_MAX_FRAME_BLOCKS).active);
    let min_c = evaluate_conduit(true, CONDUIT_MIN_FRAME_BLOCKS);
    let full = evaluate_conduit(true, CONDUIT_MAX_FRAME_BLOCKS);
    let target = [FAR[0] + 4, FAR[1], FAR[2]];
    assert!(min_c.active && !min_c.can_attack_hostiles);
    assert!(conduit_can_attack_hostile(&full, FAR, target, true));
    assert!(!conduit_can_attack_hostile(&full, FAR, target, false));

    let src = [ConduitAuraSource {
        pos: FAR,
        status: full,
    }];
    let sum = summarize_aura_buffs(target, &[beacon], &src);
    let haste = sum
        .effects
        .iter()
        .find(|e| e.effect == AuraEffectKind::Haste)
        .unwrap();
    assert_eq!(
        (sum.active_beacon_sources, sum.active_conduit_sources),
        (1, 1)
    );
    assert_eq!((haste.level, haste.source_count), (2, 2));

    let b_enc = encode_beacon_state(&beacon);
    assert_eq!(decode_beacon_state(&b_enc), Ok(beacon));
    check_bad_codec(&b_enc, decode_beacon_state);
    let bad_sel = BeaconSelection {
        primary: BeaconPower::Regeneration,
        secondary: None,
    };
    let bad_b = BeaconState::evaluate(FAR, [true; 4], true, &[], Some(bad_sel));
    assert!(decode_beacon_state(&encode_beacon_state(&bad_b)).is_err());

    let c_enc = encode_conduit_status(&full);
    assert_eq!(decode_conduit_status(&c_enc), Ok(full));
    check_bad_codec(&c_enc, decode_conduit_status);
    let bad_c = ConduitStatus {
        active: false,
        ..full
    };
    assert!(decode_conduit_status(&encode_conduit_status(&bad_c)).is_err());
}

#[test]
fn village_raid_multiwave_reward_persist_and_rejects() {
    use RaidStepEvent::{Victory, WaveCleared, WaveStarted};

    let area = RaidTriggerArea {
        center: FAR,
        radius: 32,
        active_village: true,
    };
    let outside = [FAR[0] + 64, 64, FAR[2]];
    assert!(VillageRaidState::try_start(0, FAR, area).is_none());
    assert!(VillageRaidState::try_start(2, outside, area).is_none());
    assert!(VillageRaidState::try_start(
        2,
        FAR,
        RaidTriggerArea {
            active_village: false,
            ..area
        }
    )
    .is_none());

    let mut raid = VillageRaidState::try_start(2, FAR, area)
        .unwrap()
        .with_timings(2, 200);
    let mut snap = VillageRaidSnapshot::new(raid);
    let mut ledger = BossEventLedger::new();
    for wave in 1..=raid.total_waves {
        let WaveStarted { total_enemies, .. } = snap.state.advance_ticks(2, true) else {
            panic!("expected wave start");
        };
        let bar = ledger.sync_village_raid(5, &snap.state).unwrap();
        assert_eq!(
            (bar.color, bar.style),
            (BossBarColor::Red, BossBarStyle::Segments10)
        );
        assert_eq!(bar.progress_bps, PROGRESS_BPS_SCALE);
        snap.upsert_participant(101, total_enemies, wave).unwrap();
        snap.upsert_participant(202, 0, wave).unwrap();
        let end = snap.state.record_kills(total_enemies, true);
        if wave == raid.total_waves {
            assert_eq!(end, Victory(village_hero_reward(2)));
        } else {
            assert!(matches!(end, WaveCleared { .. }));
        }
    }
    assert!(matches!(snap.state.phase, RaidPhase::Victory));
    assert!(ledger.sync_village_raid(5, &snap.state).is_none());

    let mut jump = raid.with_timings(2, 200);
    assert_eq!(raid.advance_ticks(1, true), RaidStepEvent::None);
    assert!(matches!(raid.advance_ticks(1, true), WaveStarted { .. }));
    assert!(matches!(jump.advance_ticks(2, true), WaveStarted { .. }));
    assert_eq!(raid, jump);

    let bin = snap.encode_binary().unwrap();
    assert_eq!(VillageRaidSnapshot::decode_binary(&bin), Ok(snap.clone()));
    let mut bad_magic = bin;
    bad_magic[0] ^= 0xFF;
    assert_eq!(
        VillageRaidSnapshot::decode_binary(&bad_magic),
        Err(RaidPersistError::InvalidMagic)
    );
    let oob = raid.total_waves + 1;
    let err = RaidPersistError::InvalidWaveBounds {
        current: oob,
        total: raid.total_waves,
    };
    assert_eq!(snap.upsert_participant(101, 0, oob), Err(err));
    let rew = village_hero_reward(5);
    assert_eq!(
        (
            apply_trade_discount(0, rew.discount_bps),
            apply_trade_discount(1, 10_000)
        ),
        (0, 1)
    );
    assert!(apply_trade_discount(100, rew.discount_bps) < 100);
}
