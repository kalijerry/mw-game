//! 炼金多方块、稳定度评估、跨体系催化剂与二进制编解码跨模块集成测试。

use mw_magic::magic_alchemy_codec as codec;
use mw_magic::magic_alchemy_multiblock as multi;
use mw_magic::magic_alchemy_types::{
    AbortReason, AlchemyRecipe, FeedResult, MultiblockError, MultiblockPhase as Phase,
};
use mw_magic::magic_cross_catalyst as cat;
use mw_magic::{Essence, Spectrum, BASE_STABILITY, MAX_SIDE};

fn make_side(items: &[(usize, &str)]) -> [Option<String>; MAX_SIDE] {
    let mut side: [Option<String>; MAX_SIDE] = Default::default();
    for &(slot, key) in items {
        side[slot - 1] = Some(key.to_owned());
    }
    side
}

fn recipe(id: &str, req: i32, ms: u64, ess: &[(Essence, u32)]) -> AlchemyRecipe {
    let side = make_side(&[(1, "quartz_shard"), (5, "quartz_shard")]);
    recipe_with_side(id, side, req, ms, ess)
}

fn recipe_with_side(
    id: &str,
    side: [Option<String>; MAX_SIDE],
    req: i32,
    ms: u64,
    ess: &[(Essence, u32)],
) -> AlchemyRecipe {
    AlchemyRecipe {
        id: id.to_owned(),
        main_item: "core_ingot".to_owned(),
        side,
        essence_need: Spectrum::new(ess),
        required_stability: req,
        process_ms: ms,
        output_item: "refined_alloy".to_owned(),
        output_count: 1,
        byproduct: Some(("slag_dust".to_owned(), 2)),
    }
}

fn feed_all(mb: &mut multi::AlchemyMultiblock, r: &AlchemyRecipe) {
    assert_eq!(mb.feed_item(&r.main_item), FeedResult::Main);
    for (i, slot) in r.side.iter().enumerate() {
        if let Some(k) = slot {
            assert_eq!(mb.feed_item(k), FeedResult::Side(i + 1));
        }
    }
}

fn assert_rt(mb: &multi::AlchemyMultiblock) {
    let v = mb.view();
    let bytes = codec::encode_view(&v).unwrap();
    assert_eq!(codec::decode_view(&bytes).unwrap(), v);
}

fn assert_bad_field<T: std::fmt::Debug>(res: Result<T, codec::CodecError>, want: &str) {
    match res {
        Err(codec::CodecError::InvalidField { field, .. }) => assert_eq!(field, want),
        other => panic!("expected InvalidField({want}), got {other:?}"),
    }
}

#[test]
fn stability_tiers_and_stabilizer_suppression() {
    use multi::InstabilityRisk as Risk;
    let (m, h) = (multi::MILD_DEFICIT_MAX, multi::HIGH_DEFICIT_MAX);
    assert_eq!(Risk::from_deficit(0), Risk::Stable);
    assert_eq!(Risk::from_deficit(1), Risk::Mild);
    assert_eq!(Risk::from_deficit(m), Risk::Mild);
    assert_eq!(Risk::from_deficit(m + 1), Risk::High);
    assert_eq!(Risk::from_deficit(h), Risk::High);
    assert_eq!(Risk::from_deficit(h + 1), Risk::Critical);
    assert!(!Risk::High.is_blocked() && Risk::Critical.is_blocked());

    let t1 = multi::StabilizerSpec::for_tier(1).unwrap();
    let t2 = multi::StabilizerSpec::for_tier(2).unwrap();
    assert_eq!(multi::StabilizerSpec::for_tier(0), None);
    assert_eq!(multi::StabilizerSpec::for_tier(3), None);
    let (b1, b2) = (multi::STABILIZER_T1_BONUS, multi::STABILIZER_T2_BONUS);
    let sup = multi::StabilizerSpec::total_suppression;
    assert_eq!(sup(&[(t1, true), (t2, false)]), b1);
    assert_eq!(sup(&[(t1, true), (t2, true)]), b1 + b2);

    let mut side: [Option<&str>; MAX_SIDE] = [None; MAX_SIDE];
    side[0] = Some("iron_plate");
    side[1] = Some("copper_plate");
    let req = BASE_STABILITY + 5;
    let raw = multi::evaluate_stability(&side, req, 0);
    assert_eq!(
        (raw.base.value, raw.deficit, raw.risk),
        (10, 35, Risk::Critical)
    );
    assert_eq!(raw.unpaired, vec![1, 2]);
    let s1 = multi::evaluate_stability(&side, req, b1);
    assert_eq!((s1.effective, s1.deficit, s1.risk), (25, 20, Risk::High));
    let s2 = multi::evaluate_stability(&side, req, b1 + b2);
    assert!(s2.ok() && s2.deficit == 0 && s2.risk == Risk::Stable);
}

#[test]
fn multiblock_critical_rejection_and_mid_run_power_drop_rollback() {
    let side = make_side(&[(1, "iron_plate"), (2, "copper_plate")]);
    let ess = [(Essence::Heat, 4), (Essence::Rigid, 2)];
    let r = recipe_with_side("unstable_alloy", side, 45, 6_000, &ess);
    let mut mb = multi::AlchemyMultiblock::new(0);
    let err = mb.start(r.clone()).unwrap_err();
    assert!(matches!(err, MultiblockError::CriticalInstability(_)));
    assert_eq!(mb.phase(), Phase::Idle);

    mb.set_stabilizer_bonus(multi::STABILIZER_T1_BONUS);
    assert_eq!(
        mb.start(r.clone()).unwrap().risk,
        multi::InstabilityRisk::High
    );
    assert_eq!(mb.start(r.clone()), Err(MultiblockError::Busy));

    feed_all(&mut mb, &r);
    assert_eq!(mb.feed_item("unknown_junk"), FeedResult::Rejected);
    assert!(!mb.feed_essence(&mut Spectrum::new(&[(Essence::Heat, 3)])));
    assert_eq!(mb.step(1_000), Phase::Loading);

    let mut rest = Spectrum::new(&[(Essence::Heat, 2), (Essence::Rigid, 2)]);
    assert!(mb.feed_essence(&mut rest) && rest[Essence::Heat] == 1);
    assert_eq!(mb.step(2_000), Phase::Processing { elapsed_ms: 2_000 });

    mb.set_stabilizer_bonus(0);
    let dropped = Phase::Aborted {
        reason: AbortReason::StabilityDropped,
    };
    assert_eq!(mb.step(1_000), dropped);
    assert!(mb.view().has_rollback);
    let rb = mb.collect_rollback();
    assert_eq!((rb.items.len(), rb.essence), (3, r.essence_need));
    assert!(mb.phase() == Phase::Idle && mb.collect_rollback().is_empty());
}

#[test]
fn catalyst_boost_with_multiblock_determinism_and_depletion() {
    codec::validate_all_catalyst_rules().unwrap();
    assert!(cat::all_rules_optional());
    let rule = cat::find_rule("alchemy_stabilize_boost").unwrap();
    let dir = cat::CatalystDirection::TechBoostsMagic;
    assert!(cat::rules_for_direction(dir).any(|x| x.id == rule.id));
    assert!(cat::rules_for_target("alchemy_cycle").any(|x| x.id == rule.id));
    assert_eq!(cat::time_saved_pct(rule), 35);

    let b = codec::plan_catalyst_consumption(rule, 1).unwrap();
    let d = codec::plan_catalyst_consumption(rule, 0).unwrap();
    assert_eq!((b.consumed, b.effective_ms), (1, rule.boosted_ms));
    assert_eq!((d.consumed, d.effective_ms), (0, rule.base_ms));
    assert_eq!((b.effective_power_pct, d.effective_power_pct), (100, 100));

    let st = cat::find_rule("steel_heat_catalyst").unwrap();
    let n = st.catalyst_cost;
    assert_eq!(cat::effective_duration_ms(st, n), (st.boosted_ms, n));
    assert_eq!(cat::effective_power_pct(st, n), 100 - st.power_discount_pct);
    assert_eq!(cat::effective_duration_ms(st, n - 1), (st.base_ms, 0));
    assert_eq!(cat::effective_power_pct(st, n - 1), 100);

    let r = recipe("cat_batch", 50, b.effective_ms, &[(Essence::Cast, 2)]);
    let mut one = multi::AlchemyMultiblock::new(0);
    let mut many = multi::AlchemyMultiblock::new(0);
    for mb in [&mut one, &mut many] {
        mb.start(r.clone()).unwrap();
        feed_all(mb, &r);
        assert!(mb.feed_essence(&mut Spectrum::new(&[(Essence::Cast, 2)])));
    }
    assert_eq!(one.step(b.effective_ms), Phase::Completed);
    let mut rem = b.effective_ms;
    while rem > 0 {
        let dt = rem.min(1_000);
        many.step(dt);
        rem -= dt;
    }
    assert_eq!(one.view(), many.view());
    assert_eq!(one.collect_outputs(), many.collect_outputs());
    assert!(one.collect_outputs().is_empty());
}

#[test]
fn codec_roundtrip_across_multiblock_lifecycle_and_catalyst() {
    let r = recipe("codec_batch", 50, 4_000, &[(Essence::Flow, 3)]);
    let mut mb = multi::AlchemyMultiblock::new(0);
    assert_rt(&mb);
    mb.start(r.clone()).unwrap();
    assert_rt(&mb);
    feed_all(&mut mb, &r);
    mb.feed_essence(&mut Spectrum::new(&[(Essence::Flow, 3)]));
    mb.step(1_500);
    assert_rt(&mb);
    mb.step(3_000);
    assert_eq!(mb.phase(), Phase::Completed);
    assert_rt(&mb);
    let _ = mb.collect_outputs();

    mb.start(r).unwrap();
    mb.cancel().unwrap();
    let cancel = Phase::Aborted {
        reason: AbortReason::ManualCancel,
    };
    assert_eq!(mb.phase(), cancel);
    assert_rt(&mb);

    let rule = cat::find_rule("silicon_cast_catalyst").unwrap();
    for avail in [0, rule.catalyst_cost] {
        let rec = codec::plan_catalyst_consumption(rule, avail).unwrap();
        let bytes = codec::encode_consumption(&rec).unwrap();
        assert_eq!(codec::decode_consumption(&bytes).unwrap(), rec);
    }
}

#[test]
fn codec_rejects_corrupted_payloads_and_invalid_invariants() {
    use codec::CodecError as E;
    let mut mb = multi::AlchemyMultiblock::new(0);
    let vb = codec::encode_view(&mb.view()).unwrap();
    let (mut bad, mut ver, mut ext, mut ph) = (vb.clone(), vb.clone(), vb.clone(), vb.clone());
    bad[0] ^= 0xff;
    ver[4] = codec::CODEC_VERSION + 1;
    ext.push(0x42);
    ph[6] = 99;
    assert_eq!(codec::decode_view(&bad), Err(E::InvalidMagic));
    assert_eq!(
        codec::decode_view(&ver),
        Err(E::UnsupportedVersion(codec::CODEC_VERSION + 1))
    );
    let bad_kind = codec::decode_consumption(&vb);
    assert_eq!(
        bad_kind,
        Err(E::UnexpectedKind {
            expected: 2,
            found: 1
        })
    );
    assert_eq!(codec::decode_view(&vb[..vb.len() - 1]), Err(E::Truncated));
    assert_eq!(codec::decode_view(&ext), Err(E::TrailingBytes(1)));
    assert!(matches!(
        codec::decode_view(&ph),
        Err(E::InvalidTag { field: "phase", .. })
    ));

    mb.start(recipe("abort_tag", 50, 2_000, &[])).unwrap();
    let mut stab = mb.view().stability.unwrap();
    mb.cancel().unwrap();
    let mut ab = codec::encode_view(&mb.view()).unwrap();
    ab[7] = 77;
    assert!(matches!(
        codec::decode_view(&ab),
        Err(E::InvalidTag {
            field: "abort_reason",
            ..
        })
    ));

    let bad_rec = codec::CatalystConsumption {
        rule_id: "steel_heat_catalyst".to_owned(),
        catalyst_key: "essence_heat".to_owned(),
        consumed: 4,
        effective_ms: 5_000,
        effective_power_pct: 101,
    };
    assert_bad_field(codec::encode_consumption(&bad_rec), "effective_power_pct");

    let mut mand = *cat::find_rule("steel_heat_catalyst").unwrap();
    mand.optional = false;
    assert_bad_field(codec::validate_catalyst_rule(&mand), "optional");
    stab.effective += 1;
    assert_bad_field(codec::validate_stability(&stab), "effective");
    let mut bad_idle = multi::AlchemyMultiblock::new(0).view();
    bad_idle.recipe_id = Some("stray".to_owned());
    assert_bad_field(codec::validate_view(&bad_idle), "phase");
}
