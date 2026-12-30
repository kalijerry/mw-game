//! 生存便利装备升级开关与状态紧凑二进制编解码与校验测试。

use mw_coord::{Coord, WORLD_LIMIT};
use mw_items::survival_qol::{
    decode_survival_gear, encode_survival_gear, validate_survival_gear, DeathWard, DeathWardState,
    FeedCooldown, GearCodecError, MobilityEra, RepairTier, SurvivalGearState, SurvivalGearSwitches,
    WardPos, STATE_MAGIC, STATE_VERSION,
};

#[test]
fn roundtrip_default_and_full_flight_state() {
    let default_state = SurvivalGearState::default();
    let encoded_default = encode_survival_gear(&default_state).expect("encode default");
    assert_eq!(&encoded_default[..4], &STATE_MAGIC);
    assert_eq!(encoded_default[4], STATE_VERSION);
    let decoded_default = decode_survival_gear(&encoded_default).expect("decode default");
    assert_eq!(decoded_default, default_state);

    let big_x: Coord = WORLD_LIMIT - 42;
    let big_z: Coord = -WORLD_LIMIT + 7;
    let mut state = SurvivalGearState {
        switches: SurvivalGearSwitches {
            auto_feed: true,
            auto_repair: true,
            portable_craft: true,
            flight_assist: true,
            night_vision: true,
            hazard_immune: true,
        },
        repair_tier: RepairTier::Full,
        mobility_era: MobilityEra::Flight,
        feed_ready_at_ms: 0,
        hover_remaining_ms: 6_400,
        death_ward: DeathWard {
            charges: 2,
            max_charges: 3,
            cooldown_ms: 45_000,
            anchor: Some(WardPos::new(big_x, 128, big_z)),
            state: DeathWardState::Cooldown {
                ready_at_ms: 90_000,
            },
        },
    };
    let mut cd = FeedCooldown::new();
    cd.trigger(12_000, 2_500);
    state.sync_feed_cooldown(12_000, &cd);
    assert_eq!(state.feed_ready_at_ms, 14_500);
    assert_eq!(state.feed_cooldown().remaining_ms(13_000), 1_500);

    let bytes = encode_survival_gear(&state).expect("encode flight state");
    let decoded = decode_survival_gear(&bytes).expect("decode flight state");
    assert_eq!(decoded, state);
}

#[test]
fn rejects_corrupt_headers_reserved_flags_and_trailing_bytes() {
    let mut bytes = encode_survival_gear(&SurvivalGearState::default()).expect("encode");

    let mut bad_magic = bytes.clone();
    bad_magic[0] = b'X';
    assert_eq!(
        decode_survival_gear(&bad_magic),
        Err(GearCodecError::BadMagic)
    );

    let mut bad_ver = bytes.clone();
    bad_ver[4] = STATE_VERSION + 1;
    assert_eq!(
        decode_survival_gear(&bad_ver),
        Err(GearCodecError::UnsupportedVersion(STATE_VERSION + 1))
    );

    let mut bad_flags = bytes.clone();
    bad_flags[5] = 0x80;
    assert_eq!(
        decode_survival_gear(&bad_flags),
        Err(GearCodecError::ReservedFlags(0x80))
    );

    let mut bad_tier = bytes.clone();
    bad_tier[6] = 9;
    assert_eq!(
        decode_survival_gear(&bad_tier),
        Err(GearCodecError::InvalidRepairTier(9))
    );

    let mut bad_era = bytes.clone();
    bad_era[7] = 5;
    assert_eq!(
        decode_survival_gear(&bad_era),
        Err(GearCodecError::InvalidMobilityEra(5))
    );

    bytes.push(0);
    assert_eq!(
        decode_survival_gear(&bytes),
        Err(GearCodecError::TrailingBytes)
    );

    assert_eq!(
        decode_survival_gear(&bytes[..6]),
        Err(GearCodecError::Truncated)
    );
}

#[test]
fn rejects_invalid_ward_and_locked_capabilities() {
    let locked_flight = SurvivalGearState {
        switches: SurvivalGearSwitches {
            flight_assist: true,
            ..SurvivalGearSwitches::default()
        },
        mobility_era: MobilityEra::Enhanced,
        ..SurvivalGearState::default()
    };
    assert_eq!(
        encode_survival_gear(&locked_flight),
        Err(GearCodecError::CapabilityLocked {
            capability: "flight_assist",
            era: MobilityEra::Enhanced,
        })
    );

    let locked_nv = SurvivalGearState {
        switches: SurvivalGearSwitches {
            night_vision: true,
            ..SurvivalGearSwitches::default()
        },
        mobility_era: MobilityEra::Glider,
        ..SurvivalGearState::default()
    };
    assert_eq!(
        validate_survival_gear(&locked_nv),
        Err(GearCodecError::CapabilityLocked {
            capability: "night_vision",
            era: MobilityEra::Glider,
        })
    );

    let excess_hover = SurvivalGearState {
        mobility_era: MobilityEra::Glider,
        hover_remaining_ms: 2_501,
        ..SurvivalGearState::default()
    };
    assert_eq!(
        validate_survival_gear(&excess_hover),
        Err(GearCodecError::HoverExceedsEraMax {
            hover_ms: 2_501,
            max_ms: 2_500,
        })
    );

    let bad_charges = SurvivalGearState {
        death_ward: DeathWard {
            charges: 3,
            max_charges: 2,
            cooldown_ms: 1_000,
            anchor: None,
            state: DeathWardState::Ready,
        },
        ..SurvivalGearState::default()
    };
    assert_eq!(
        validate_survival_gear(&bad_charges),
        Err(GearCodecError::WardChargesExceedMax {
            charges: 3,
            max_charges: 2,
        })
    );

    let mismatch_ready = SurvivalGearState {
        death_ward: DeathWard {
            charges: 0,
            max_charges: 1,
            cooldown_ms: 1_000,
            anchor: None,
            state: DeathWardState::Ready,
        },
        ..SurvivalGearState::default()
    };
    assert_eq!(
        validate_survival_gear(&mismatch_ready),
        Err(GearCodecError::WardStateMismatch)
    );

    let out_of_bounds = SurvivalGearState {
        death_ward: DeathWard::new(1, 1_000, Some(WardPos::new(WORLD_LIMIT + 1, 0, 0))),
        ..SurvivalGearState::default()
    };
    assert_eq!(
        validate_survival_gear(&out_of_bounds),
        Err(GearCodecError::AnchorOutOfBounds)
    );
}
