//! 信标、潮涌核心、凋蚀首领与深暗盲守紧凑二进制编解码集成测试。

use mw_combat::beacon_conduit::{
    evaluate_conduit, BeaconPower, BeaconSelection, BeaconState, RgbColor,
};
use mw_combat::boss_beacon_codec::{
    decode_beacon_state, decode_conduit_status, decode_wither_boss_state, encode_beacon_state,
    encode_conduit_status, encode_wither_boss_state, BOSS_BEACON_CODEC_VERSION,
};
use mw_combat::deep_warden::{DeepWardenPhase, DeepWardenState, WarningTracker};
use mw_combat::deep_warden_codec::{decode_deep_warden_state, encode_deep_warden_state};
use mw_combat::wither_boss::{
    SummonMaterial, SummonOrientation, WitherBossState, WitherPhase, WitherSummonPattern,
    WITHER_MAX_HEALTH,
};
use mw_coord::Coord;

#[test]
fn beacon_roundtrip_and_extreme_coords() {
    let state = BeaconState::evaluate(
        [Coord::MIN, 64, Coord::MAX],
        [true, true, true, true],
        true,
        &[RgbColor::new(255, 0, 0), RgbColor::new(0, 0, 255)],
        Some(BeaconSelection {
            primary: BeaconPower::Haste,
            secondary: Some(BeaconPower::Regeneration),
        }),
    );
    let encoded = encode_beacon_state(&state);
    assert_eq!(encoded[0], BOSS_BEACON_CODEC_VERSION);
    let decoded = decode_beacon_state(&encoded).expect("valid beacon decode");
    assert_eq!(decoded, state);

    let none_sel = BeaconState::evaluate([0, 0, 0], [false; 4], false, &[], None);
    let decoded_none =
        decode_beacon_state(&encode_beacon_state(&none_sel)).expect("valid empty beacon");
    assert_eq!(decoded_none, none_sel);
}

#[test]
fn beacon_rejects_corrupt_records() {
    let valid = BeaconState::evaluate(
        [1, 2, 3],
        [true, true, false, false],
        true,
        &[],
        Some(BeaconSelection {
            primary: BeaconPower::Speed,
            secondary: None,
        }),
    );
    let bytes = encode_beacon_state(&valid);

    let mut bad_ver = bytes.clone();
    bad_ver[0] = 99;
    assert!(decode_beacon_state(&bad_ver).is_err());

    let mut bad_tag = bytes.clone();
    bad_tag[1] = 0xFF;
    assert!(decode_beacon_state(&bad_tag).is_err());

    assert!(decode_beacon_state(&bytes[..bytes.len() - 1]).is_err());

    let mut trailing = bytes.clone();
    trailing.push(0);
    assert!(decode_beacon_state(&trailing).is_err());

    let mut bad_layers = bytes.clone();
    bad_layers[2 + 24] = 5;
    assert!(decode_beacon_state(&bad_layers).is_err());

    let mut bad_primary = bytes;
    let primary_offset = 2 + 24 + 1 + 1 + 3 + 1;
    bad_primary[primary_offset] = 5; // Regeneration cannot be primary
    assert!(decode_beacon_state(&bad_primary).is_err());
}

#[test]
fn conduit_roundtrip_and_invariants() {
    for (wet, blocks) in [(false, 42), (true, 10), (true, 21), (true, 42)] {
        let status = evaluate_conduit(wet, blocks);
        let bytes = encode_conduit_status(&status);
        let decoded = decode_conduit_status(&bytes).expect("valid conduit decode");
        assert_eq!(decoded, status);
    }

    let mut bad_inactive = evaluate_conduit(false, 20);
    bad_inactive.radius = 32;
    assert!(decode_conduit_status(&encode_conduit_status(&bad_inactive)).is_err());

    let mut bad_attack = evaluate_conduit(true, 21);
    bad_attack.can_attack_hostiles = true;
    assert!(decode_conduit_status(&encode_conduit_status(&bad_attack)).is_err());

    let mut bad_blocks = evaluate_conduit(true, 42);
    bad_blocks.frame_blocks = 43;
    assert!(decode_conduit_status(&encode_conduit_status(&bad_blocks)).is_err());
}

#[test]
fn wither_roundtrip_and_invariants() {
    let pattern = WitherSummonPattern {
        base_pos: [Coord::MIN + 10, 70, Coord::MAX - 10],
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
    let mut boss = WitherBossState::try_summon(pattern).expect("summon valid");
    assert_eq!(
        decode_wither_boss_state(&encode_wither_boss_state(&boss)).unwrap(),
        boss
    );

    boss.phase = WitherPhase::ArmoredCharge;
    boss.health = WITHER_MAX_HEALTH / 2;
    assert_eq!(
        decode_wither_boss_state(&encode_wither_boss_state(&boss)).unwrap(),
        boss
    );

    let mut bad_armored = boss;
    bad_armored.health = WITHER_MAX_HEALTH / 2 + 1;
    assert!(decode_wither_boss_state(&encode_wither_boss_state(&bad_armored)).is_err());

    let mut bad_defeated = boss;
    bad_defeated.phase = WitherPhase::Defeated;
    bad_defeated.health = 10;
    assert!(decode_wither_boss_state(&encode_wither_boss_state(&bad_defeated)).is_err());

    boss.phase = WitherPhase::Defeated;
    boss.health = 0;
    boss.star_core_dropped = true;
    assert_eq!(
        decode_wither_boss_state(&encode_wither_boss_state(&boss)).unwrap(),
        boss
    );
}

#[test]
fn deep_warden_roundtrip_and_key_order_validation() {
    let mut warden = DeepWardenState::new([Coord::MIN, -40, Coord::MAX]);
    warden.phase = DeepWardenPhase::SonicCharging {
        target_id: 42,
        charge_remaining_ticks: 12,
    };
    warden.warning = WarningTracker {
        level: 3,
        decay_remaining_ticks: 600,
        decay_interval_ticks: 1_200,
    };
    warden.anger_by_target.insert(7, 50);
    warden.anger_by_target.insert(42, 120);
    warden.last_known_positions.insert(7, [1, 2, 3]);
    warden
        .last_known_positions
        .insert(42, [Coord::MAX, -10, Coord::MIN]);
    warden.anger_decay_accum_ticks = 9;
    warden.sonic_cooldown_ticks = 55;
    warden.elapsed_ticks = 1_000;

    let bytes = encode_deep_warden_state(&warden);
    let decoded = decode_deep_warden_state(&bytes).expect("valid deep warden decode");
    assert_eq!(decoded, warden);

    // 破坏 anger_by_target 键顺序（将第二个键 42 改为 7，触发非严格升序错误）。
    let mut unsorted = bytes;
    let phase_bytes = 1 + 8 + 4; // SonicCharging
    let warning_bytes = 1 + 8 + 8;
    let anger_len_offset = 2 + 24 + 4 + 4 + phase_bytes + warning_bytes;
    let second_key_offset = anger_len_offset + 4 + 10;
    unsorted[second_key_offset..second_key_offset + 8].copy_from_slice(&7u64.to_le_bytes());
    assert!(decode_deep_warden_state(&unsorted).is_err());

    let mut bad_warning = warden;
    bad_warning.warning.level = 0;
    bad_warning.warning.decay_remaining_ticks = 10;
    assert!(decode_deep_warden_state(&encode_deep_warden_state(&bad_warning)).is_err());

    let mut bad_defeated = DeepWardenState::new([0, 0, 0]);
    bad_defeated.phase = DeepWardenPhase::Defeated;
    assert!(decode_deep_warden_state(&encode_deep_warden_state(&bad_defeated)).is_err());
}
