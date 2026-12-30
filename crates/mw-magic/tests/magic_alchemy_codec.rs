//! 自动化注魔/炼金多方块紧凑二进制编解码与催化剂消耗校验测试。

use mw_magic::magic_alchemy_codec::{
    decode_consumption, decode_spectrum, decode_view, encode_consumption, encode_spectrum,
    encode_view, plan_catalyst_consumption, validate_all_catalyst_rules, validate_catalyst_rule,
    validate_view, CatalystConsumption, CodecError, CODEC_MAGIC, CODEC_VERSION, SPECTRUM_BYTES,
};
use mw_magic::magic_alchemy_multiblock::{
    evaluate_stability, AbortReason, MultiblockPhase, MultiblockView,
};
use mw_magic::magic_cross_catalyst::{find_rule, CatalystDirection, CatalystRule};
use mw_magic::{Essence, Spectrum, MAX_SIDE};

fn sample_stability() -> mw_magic::magic_alchemy_stability::MultiblockStability {
    let mut side: [Option<&str>; MAX_SIDE] = [None; MAX_SIDE];
    side[0] = Some("iron_ingot");
    side[1] = Some("coke");
    evaluate_stability(&side, 60, 15)
}

#[test]
fn spectrum_round_trip_and_length_errors() {
    let spec = Spectrum::new(&[(Essence::Rigid, 3), (Essence::Heat, 17), (Essence::Ash, 42)]);
    let bytes = encode_spectrum(&spec);
    assert_eq!(bytes.len(), SPECTRUM_BYTES);
    assert_eq!(decode_spectrum(&bytes).unwrap(), spec);
    assert_eq!(
        decode_spectrum(&bytes[..SPECTRUM_BYTES - 1]),
        Err(CodecError::Truncated)
    );
    let mut extra = bytes.to_vec();
    extra.push(0);
    assert_eq!(decode_spectrum(&extra), Err(CodecError::TrailingBytes(1)));
}

#[test]
fn view_round_trip_covers_all_phases() {
    let stab = sample_stability();
    let views = vec![
        MultiblockView {
            phase: MultiblockPhase::Idle,
            recipe_id: None,
            stability: None,
            elapsed_ms: 0,
            total_ms: 0,
            missing_essence: Spectrum::default(),
            has_output: false,
            has_rollback: false,
        },
        MultiblockView {
            phase: MultiblockPhase::Loading,
            recipe_id: Some("alloy_prism".into()),
            stability: Some(stab.clone()),
            elapsed_ms: 0,
            total_ms: 2_000,
            missing_essence: Spectrum::new(&[(Essence::Flow, 5)]),
            has_output: false,
            has_rollback: false,
        },
        MultiblockView {
            phase: MultiblockPhase::Processing { elapsed_ms: 750 },
            recipe_id: Some("alloy_prism".into()),
            stability: Some(stab.clone()),
            elapsed_ms: 750,
            total_ms: 2_000,
            missing_essence: Spectrum::default(),
            has_output: false,
            has_rollback: false,
        },
        MultiblockView {
            phase: MultiblockPhase::Completed,
            recipe_id: None,
            stability: None,
            elapsed_ms: 2_000,
            total_ms: 2_000,
            missing_essence: Spectrum::default(),
            has_output: true,
            has_rollback: false,
        },
        MultiblockView {
            phase: MultiblockPhase::Aborted {
                reason: AbortReason::CriticalInstability,
            },
            recipe_id: None,
            stability: None,
            elapsed_ms: 0,
            total_ms: 2_000,
            missing_essence: Spectrum::default(),
            has_output: false,
            has_rollback: true,
        },
        MultiblockView {
            phase: MultiblockPhase::Aborted {
                reason: AbortReason::StabilityDropped,
            },
            recipe_id: None,
            stability: None,
            elapsed_ms: 300,
            total_ms: 2_000,
            missing_essence: Spectrum::default(),
            has_output: false,
            has_rollback: true,
        },
        MultiblockView {
            phase: MultiblockPhase::Aborted {
                reason: AbortReason::ManualCancel,
            },
            recipe_id: None,
            stability: None,
            elapsed_ms: 100,
            total_ms: 2_000,
            missing_essence: Spectrum::default(),
            has_output: false,
            has_rollback: true,
        },
    ];

    for view in views {
        let encoded = encode_view(&view).unwrap();
        assert_eq!(&encoded[..4], &CODEC_MAGIC);
        assert_eq!(encoded[4], CODEC_VERSION);
        let decoded = decode_view(&encoded).unwrap();
        assert_eq!(decoded, view);
    }
}

#[test]
fn view_decoder_rejects_corrupted_or_inconsistent_frames() {
    let view = MultiblockView {
        phase: MultiblockPhase::Idle,
        recipe_id: None,
        stability: None,
        elapsed_ms: 0,
        total_ms: 0,
        missing_essence: Spectrum::default(),
        has_output: false,
        has_rollback: false,
    };
    let encoded = encode_view(&view).unwrap();

    let mut bad_magic = encoded.clone();
    bad_magic[0] = b'X';
    assert_eq!(decode_view(&bad_magic), Err(CodecError::InvalidMagic));

    let mut bad_ver = encoded.clone();
    bad_ver[4] = 99;
    assert_eq!(
        decode_view(&bad_ver),
        Err(CodecError::UnsupportedVersion(99))
    );

    let mut trailing = encoded.clone();
    trailing.push(0xAA);
    assert_eq!(decode_view(&trailing), Err(CodecError::TrailingBytes(1)));

    assert_eq!(
        decode_view(&encoded[..encoded.len() - 2]),
        Err(CodecError::Truncated)
    );

    let invalid = MultiblockView {
        elapsed_ms: 500,
        total_ms: 100,
        ..view
    };
    assert!(matches!(
        validate_view(&invalid),
        Err(CodecError::InvalidField {
            field: "elapsed_ms",
            ..
        })
    ));
}

#[test]
fn catalyst_rules_validation_and_consumption_codec() {
    assert_eq!(validate_all_catalyst_rules(), Ok(()));

    let rule = find_rule("steel_heat_catalyst").unwrap();
    let boosted = plan_catalyst_consumption(rule, 10).unwrap();
    assert_eq!(boosted.consumed, rule.catalyst_cost);
    assert_eq!(boosted.effective_ms, rule.boosted_ms);
    assert_eq!(boosted.effective_power_pct, 100 - rule.power_discount_pct);

    let fallback = plan_catalyst_consumption(rule, 0).unwrap();
    assert_eq!(fallback.consumed, 0);
    assert_eq!(fallback.effective_ms, rule.base_ms);
    assert_eq!(fallback.effective_power_pct, 100);

    for rec in [boosted, fallback] {
        let bytes = encode_consumption(&rec).unwrap();
        assert_eq!(decode_consumption(&bytes).unwrap(), rec);
    }

    let forced_rule = CatalystRule {
        id: "forced_test",
        direction: CatalystDirection::MagicBoostsTech,
        target_key: "ingot_steel",
        catalyst_key: "essence_heat",
        catalyst_cost: 2,
        base_ms: 5_000,
        boosted_ms: 3_000,
        power_discount_pct: 10,
        optional: false,
        note: "invalid non-optional test rule",
    };
    assert!(matches!(
        validate_catalyst_rule(&forced_rule),
        Err(CodecError::InvalidField {
            field: "optional",
            ..
        })
    ));

    let bad_rec = CatalystConsumption {
        rule_id: "x".into(),
        catalyst_key: "y".into(),
        consumed: 1,
        effective_ms: 100,
        effective_power_pct: 101,
    };
    assert!(encode_consumption(&bad_rec).is_err());
}
