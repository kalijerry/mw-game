//! 首领、信标、潮涌核心与村落劫掠编解码及账本归约统一契约测试。
//! 覆盖跨类型魔数/标签混淆拒收、全前缀截断与尾随字节拒收、64 位 [`Coord`] 大坐标/负坐标往返，
//! 以及解码后喂入 `boss_event_ledger` 的归约一致性。

use mw_combat::beacon_conduit::{
    evaluate_conduit, BeaconPower, BeaconSelection, BeaconState, ConduitStatus, RgbColor,
};
use mw_combat::boss_beacon_codec::{
    decode_beacon_state, decode_conduit_status, decode_wither_boss_state, encode_beacon_state,
    encode_conduit_status, encode_wither_boss_state, BOSS_BEACON_CODEC_VERSION,
};
use mw_combat::boss_event_ledger::{
    summarize_aura_buffs, AuraEffectKind, BossBarId, BossEventKind, BossEventLedger,
    ConduitAuraSource,
};
use mw_combat::deep_warden::{DeepWardenPhase, DeepWardenState, WarningTracker};
use mw_combat::deep_warden_codec::{decode_deep_warden_state, encode_deep_warden_state};
use mw_combat::village_raid::{
    village_hero_reward, within_village_boundary, RaidPhase, RaidStepEvent, RaidTriggerArea,
    VillageRaidState,
};
use mw_combat::village_raid_persist::{
    RaidPersistError, VillageHeroRecord, VillageRaidSnapshot, VILLAGE_RAID_CODEC_VERSION,
};
use mw_combat::wither_boss::{
    SummonMaterial, SummonOrientation, WitherBossState, WitherDamageKind, WitherSummonPattern,
    WITHER_MAX_HEALTH,
};
use mw_coord::Coord;

const FAR_POS: Coord = 3_000_000_000_000;
const FAR_NEG: Coord = -4_500_000_000_000;

fn sample_beacon(pos: [Coord; 3]) -> BeaconState {
    BeaconState::evaluate(
        pos,
        [true, true, true, true],
        true,
        &[RgbColor::new(20, 180, 240)],
        Some(BeaconSelection {
            primary: BeaconPower::Haste,
            secondary: Some(BeaconPower::Regeneration),
        }),
    )
}

fn sample_conduit() -> ConduitStatus {
    evaluate_conduit(true, 42)
}

fn sample_wither(base_pos: [Coord; 3]) -> WitherBossState {
    let p = WitherSummonPattern {
        base_pos,
        orientation: SummonOrientation::AlongZ,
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
    WitherBossState::try_summon(p)
        .expect("valid wither")
        .with_charge_ticks(2)
}

fn sample_warden(pos: [Coord; 3], target_pos: [Coord; 3]) -> DeepWardenState {
    let mut w = DeepWardenState::new(pos);
    w.phase = DeepWardenPhase::Investigating {
        target_pos,
        idle_remaining_ticks: 420,
    };
    w.warning = WarningTracker {
        level: 2,
        decay_remaining_ticks: 300,
        decay_interval_ticks: 1_200,
    };
    w.anger_by_target.extend([(11, 45), (29, 95)]);
    w.last_known_positions.extend([(11, pos), (29, target_pos)]);
    w.anger_decay_accum_ticks = 17;
    w.sonic_cooldown_ticks = 40;
    w.elapsed_ticks = 9_999;
    w
}

fn sample_raid(center: [Coord; 3]) -> VillageRaidSnapshot {
    let area = RaidTriggerArea {
        center,
        radius: 64,
        active_village: true,
    };
    let mut state = VillageRaidState::try_start(3, center, area)
        .expect("raid start")
        .with_timings(6, 8_000);
    assert!(matches!(
        state.advance_ticks(6, true),
        RaidStepEvent::WaveStarted { wave: 1, .. }
    ));
    let RaidPhase::Active {
        wave_total_enemies, ..
    } = state.phase
    else {
        panic!("expected active wave");
    };
    let kills = (wave_total_enemies / 2).max(1);
    assert_eq!(state.record_kills(kills, true), RaidStepEvent::None);
    let mut snap = VillageRaidSnapshot::new(state);
    snap.upsert_participant(101, kills, 1).expect("participant");
    snap.hero_records.push(VillageHeroRecord {
        player_id: 101,
        reward: village_hero_reward(3),
        remaining_ticks: 1_200,
        gift_claimed: false,
    });
    snap
}

fn check_framed(
    label: &str,
    bytes: &[u8],
    ver_off: usize,
    bad_ver: u8,
    decode: fn(&[u8]) -> Result<(), String>,
) {
    for cut in 0..bytes.len() {
        assert!(decode(&bytes[..cut]).is_err(), "{label} cut {cut}");
    }
    for suffix in [&[0u8][..], &[0xA5, 0x5A][..]] {
        let mut ext = bytes.to_vec();
        ext.extend_from_slice(suffix);
        assert!(decode(&ext).is_err(), "{label} trailing {}", suffix.len());
    }
    let mut wrong_ver = bytes.to_vec();
    wrong_ver[ver_off] = bad_ver;
    assert!(decode(&wrong_ver).is_err(), "{label} bad ver {bad_ver}");
}

#[test]
fn cross_type_magic_and_tag_confusion_rejected() {
    let origin: [Coord; 3] = [FAR_POS, -128, FAR_NEG];
    let beacon = encode_beacon_state(&sample_beacon(origin));
    let conduit = encode_conduit_status(&sample_conduit());
    let wither = encode_wither_boss_state(&sample_wither(origin));
    let warden = encode_deep_warden_state(&sample_warden(origin, [FAR_NEG, 0, FAR_POS]));
    let raid = sample_raid(origin).encode_binary().expect("encode raid");

    let named: [(&str, &[u8]); 5] = [
        ("beacon", &beacon),
        ("conduit", &conduit),
        ("wither", &wither),
        ("deep_warden", &warden),
        ("village_raid", &raid),
    ];
    for (name, b) in named {
        assert_eq!(decode_beacon_state(b).is_ok(), name == "beacon", "{name}");
        assert_eq!(
            decode_conduit_status(b).is_ok(),
            name == "conduit",
            "{name}"
        );
        assert_eq!(
            decode_wither_boss_state(b).is_ok(),
            name == "wither",
            "{name}"
        );
        assert_eq!(
            decode_deep_warden_state(b).is_ok(),
            name == "deep_warden",
            "{name}"
        );
        let raid_res = VillageRaidSnapshot::decode_binary(b);
        if name == "village_raid" {
            assert!(raid_res.is_ok());
        } else {
            assert_eq!(raid_res, Err(RaidPersistError::InvalidMagic), "{name}");
        }
    }
}

#[test]
fn all_codecs_reject_every_truncation_trailing_and_bad_version() {
    let origin: [Coord; 3] = [-1024, 64, 2048];
    let v = BOSS_BEACON_CODEC_VERSION.wrapping_add(1);
    let rv = VILLAGE_RAID_CODEC_VERSION.wrapping_add(1);
    let beacon = encode_beacon_state(&sample_beacon(origin));
    let conduit = encode_conduit_status(&sample_conduit());
    let wither = encode_wither_boss_state(&sample_wither(origin));
    let warden = encode_deep_warden_state(&sample_warden(origin, [0, 64, 0]));
    let raid = sample_raid(origin).encode_binary().expect("encode raid");

    check_framed("beacon", &beacon, 0, v, |b| {
        decode_beacon_state(b).map(|_| ())
    });
    check_framed("conduit", &conduit, 0, v, |b| {
        decode_conduit_status(b).map(|_| ())
    });
    check_framed("wither", &wither, 0, v, |b| {
        decode_wither_boss_state(b).map(|_| ())
    });
    check_framed("deep_warden", &warden, 0, v, |b| {
        decode_deep_warden_state(b).map(|_| ())
    });
    check_framed("village_raid", &raid, 4, rv, |b| {
        VillageRaidSnapshot::decode_binary(b)
            .map(|_| ())
            .map_err(|e| e.to_string())
    });
}

#[test]
fn large_and_negative_coord_roundtrip_and_ledger_reduction_match() {
    let base: [Coord; 3] = [FAR_NEG, -512, FAR_POS];
    let nearby: [Coord; 3] = [base[0] + 8, base[1], base[2] - 8];

    let beacon = sample_beacon(base);
    let conduit = sample_conduit();
    let mut wither = sample_wither(base);
    wither.advance_ticks(2, false);
    wither.apply_damage(WITHER_MAX_HEALTH / 2, WitherDamageKind::Melee);
    let warden = sample_warden(base, nearby);
    let raid = sample_raid(base);

    let d_beacon = decode_beacon_state(&encode_beacon_state(&beacon)).expect("beacon");
    let d_conduit = decode_conduit_status(&encode_conduit_status(&conduit)).expect("conduit");
    let d_wither = decode_wither_boss_state(&encode_wither_boss_state(&wither)).expect("wither");
    let d_warden = decode_deep_warden_state(&encode_deep_warden_state(&warden)).expect("warden");
    let d_raid = VillageRaidSnapshot::decode_binary(&raid.encode_binary().expect("enc raid"))
        .expect("dec raid");

    assert_eq!(d_beacon, beacon);
    assert_eq!(d_conduit, conduit);
    assert_eq!(d_wither, wither);
    assert_eq!(d_warden, warden);
    assert_eq!(d_raid, raid);
    assert!(d_beacon.affects_pos(nearby));
    assert!(d_warden.is_in_darkness_aura(nearby));
    assert!(within_village_boundary(
        nearby,
        d_raid.state.village_center,
        d_raid.state.village_radius
    ));

    let mut orig = BossEventLedger::new();
    orig.sync_wither(1, &wither);
    orig.sync_deep_warden(2, &warden);
    orig.sync_village_raid(3, &raid.state);

    let mut dec = BossEventLedger::new();
    // 颠倒同步顺序以确认解码后归约仍具备确定性排序。
    dec.sync_village_raid(3, &d_raid.state);
    dec.sync_wither(1, &d_wither);
    dec.sync_deep_warden(2, &d_warden);

    assert_eq!(dec.active_count(), 3);
    assert_eq!(dec.snapshot(), orig.snapshot());
    assert_eq!(
        dec.get(BossBarId::new(BossEventKind::WitherBoss, 1)),
        orig.get(BossBarId::new(BossEventKind::WitherBoss, 1))
    );

    let aura_orig = summarize_aura_buffs(
        nearby,
        &[beacon],
        &[ConduitAuraSource {
            pos: base,
            status: conduit,
        }],
    );
    let aura_dec = summarize_aura_buffs(
        nearby,
        &[d_beacon],
        &[ConduitAuraSource {
            pos: base,
            status: d_conduit,
        }],
    );
    assert_eq!(aura_dec, aura_orig);
    assert_eq!(aura_dec.active_beacon_sources, 1);
    assert_eq!(aura_dec.active_conduit_sources, 1);
    assert!(aura_dec
        .effects
        .iter()
        .any(|e| e.effect == AuraEffectKind::Haste && e.source_count == 2));
}
