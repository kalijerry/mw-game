//! 燃烧器防套利、失稳停机与稳谐砖恢复、生质祭坛后续批及五种刻印的单元测试。

use crate::{
    apply_compress_sigil, apply_sigil_click, apply_water_sigil, area_in_bounds, calc_level_column,
    charge_account, estimate_portable_ms, orb_account_cap, portable_cap_ml, portable_speed_per_s,
    reactor_can_withdraw, run_area_level_fill, run_area_place, sigil_click_cost, stasis_slots,
    stasis_spoil_ms, verify_base_spectra_no_arbitrage, verify_no_arbitrage, AreaGrower,
    EssenceBurner, EssenceJar, SigilHaste, SigilKind, WarpGuard, BURNER_ENERGY_PER_HEAT,
    BURNER_FUEL_CAP, GROWER_COST_ML, GROWER_PERIOD_MS, JAR_CAP_ML, STASIS_BOX_SLOTS, WARP_STOP_AT,
    WARP_WARN_AT,
};
use mw_magic::{Essence, Spectrum};
use mw_rites::magic_life_essence_altar_later::Liquid;
use mw_rites::{BatchRefuse, RiteError, WarpNotice};
use mw_runtime::sites::Site;
use std::collections::BTreeMap;

#[test]
fn base_spectra_has_no_arbitrage_and_synthetic_profit_fails() {
    assert!(verify_base_spectra_no_arbitrage().is_ok());

    let mut bad = BTreeMap::new();
    bad.insert(
        "base:overheat_sample".to_owned(),
        Spectrum::new(&[(Essence::Heat, 10)]),
    );
    // 10 份炽耗时 5000ms，析谐耗能 50_000；若单份产热抬高到 6，则产出 60_000 > 50_000。
    let err = verify_no_arbitrage(&bad, 6).unwrap_err();
    assert_eq!(err.len(), 1);
    assert_eq!(err[0].item, "base:overheat_sample");
    assert_eq!(err[0].spent, 50_000);
    assert_eq!(err[0].gained, 60_000);
    assert!(verify_no_arbitrage(&bad, BURNER_ENERGY_PER_HEAT).is_ok());
}

#[test]
fn burner_split_matches_whole_and_round_trips_exact_reserve() {
    let mut whole = EssenceBurner::with_heat(4).unwrap();
    let got_whole = whole.draw(3, 1_500);

    let mut split = EssenceBurner::with_heat(4).unwrap();
    let a = split.draw(3, 375);
    let mid = EssenceBurner::decode(&split.encode()).unwrap();
    assert_eq!(mid, split);
    split = mid;
    let b = split.draw(3, 1_125);

    assert_eq!(got_whole, 4_500);
    assert_eq!(a + b, got_whole);
    assert_eq!(split.view().heat, whole.view().heat);
    assert_eq!(split.view().reserve_milli, whole.view().reserve_milli);
    assert_eq!(split.view().drawn_milli, whole.view().drawn_milli);
    assert_eq!(split.view().fuel_cap, BURNER_FUEL_CAP);

    assert!(EssenceBurner::with_heat(BURNER_FUEL_CAP + 1).is_err());
    let mut bad = split.encode();
    bad.push(0);
    assert!(EssenceBurner::decode(&bad).is_err());
    assert!(EssenceBurner::decode(&bad[..4]).is_err());

    let mut site = EssenceBurner::place(&[]).unwrap();
    site.edit("fill", &["heat", "2"]).unwrap();
    site.edit("demand", &["2"]).unwrap();
    assert!(site.advance(0, 500, 0));
    assert_eq!(site.view().drawn_milli, 1_000);
}

#[test]
fn warp_guard_warns_halts_protects_output_and_stabilizes() {
    let mut wg = WarpGuard::new();
    assert_eq!(wg.notice(), WarpNotice::None);
    assert!(wg.can_start());

    // 输出保护拒绝时计数不变。
    assert_eq!(wg.on_craft(5, false, 2), Err(BatchRefuse::OutputProtected));
    assert_eq!(wg.counter(), 0);

    // 推至预警线。
    assert_eq!(wg.on_craft(WARP_WARN_AT, true, 0), Ok(WarpNotice::Warn));
    assert_eq!(wg.notice(), WarpNotice::Warn);
    assert!(wg.can_start());

    // 推至停机线。
    assert_eq!(
        wg.on_craft(WARP_STOP_AT - WARP_WARN_AT, true, 0),
        Ok(WarpNotice::Stop)
    );
    assert!(!wg.can_start());
    assert_eq!(wg.on_craft(1, true, 0), Err(BatchRefuse::Halted));

    // 在制批次仍可收尾，但继续受输出保护约束。
    assert_eq!(
        wg.finish_started(3, false, 1),
        Err(BatchRefuse::OutputProtected)
    );
    assert_eq!(wg.finish_started(3, true, 1), Ok(WarpNotice::Stop));
    assert_eq!(wg.counter(), WARP_STOP_AT + 2);

    let back = WarpGuard::decode(&wg.encode()).unwrap();
    assert_eq!(back, wg);
    assert!(WarpGuard::decode(&[2, 0, 0, 0, 0]).is_err());

    // 稳谐砖清零恢复。
    wg.stabilize();
    assert_eq!(wg.counter(), 0);
    assert!(wg.can_start());
    assert_eq!(wg.view().notice, WarpNotice::None);
}

#[test]
fn stasis_portable_jar_and_orb_cap_rules_work() {
    assert_eq!(stasis_slots(), STASIS_BOX_SLOTS);
    assert_eq!(stasis_spoil_ms(5_000, true), 0);
    assert_eq!(stasis_spoil_ms(5_000, false), 5_000);
    assert!(!reactor_can_withdraw(true));
    assert!(reactor_can_withdraw(false));

    assert_eq!(portable_cap_ml(), 2_000);
    assert_eq!(portable_speed_per_s(), 10);
    assert_eq!(estimate_portable_ms(100, 100, 0), 10_000);
    assert_eq!(orb_account_cap(1_000, 0), 1_000);
    assert_eq!(orb_account_cap(1_000, 4), 1_400);
    assert_eq!(orb_account_cap(1_000, 9), 1_400);

    let mut jar = EssenceJar::default();
    assert_eq!(jar.fill(Liquid::Water, 600), Ok(600));
    assert!(jar.fill(Liquid::Biomass, 100).is_err());
    assert_eq!(jar.fill(Liquid::Water, 600), Ok(400));
    assert_eq!(jar.contents(), Some((Liquid::Water, JAR_CAP_ML)));
    assert_eq!(EssenceJar::decode(&jar.encode()).unwrap(), jar);
    assert_eq!(jar.pour(JAR_CAP_ML), JAR_CAP_ML);
    assert_eq!(jar.fill(Liquid::Biomass, 100), Ok(100));
    assert!(EssenceJar::decode(&[1, 1, 0, 0, 0, 0]).is_err());
    assert!(EssenceJar::decode(&[1, 1, 0xe9, 0x03, 0, 0]).is_err());
}

#[test]
fn area_devices_and_grower_split_steps_stay_consistent() {
    assert!(area_in_bounds(4, -4, 0));
    assert!(!area_in_bounds(5, 0, 0));
    assert!(!area_in_bounds(i64::MAX, 0, 0));
    assert!(!area_in_bounds(i64::MIN, 0, 0));
    assert!(!area_in_bounds(0, i64::MIN, 0));
    assert!(!area_in_bounds(0, 0, i64::MIN));
    assert_eq!(calc_level_column(10, 6), Ok((4, 0)));
    assert_eq!(calc_level_column(3, 8), Ok((0, 5)));
    assert!(calc_level_column(i64::MAX, 0).is_err());

    let need = BTreeMap::from([("base:stone".to_owned(), 5)]);
    let mut chest = BTreeMap::from([("base:stone".to_owned(), 3)]);
    let placed = run_area_place(&need, &mut chest);
    assert_eq!(placed.placed, 3);
    assert_eq!(placed.missing.get("base:stone"), Some(&2));
    let filled = run_area_level_fill("base:stone", 2, &mut chest);
    assert_eq!(filled.placed, 0);

    let mut whole = AreaGrower::new(77);
    let mut bal_w = GROWER_COST_ML * 5;
    let out_w = whole.step(GROWER_PERIOD_MS * 3, &mut bal_w, 6);

    let mut split = AreaGrower::new(77);
    let mut bal_s = GROWER_COST_ML * 5;
    let mut out_s = split.step(GROWER_PERIOD_MS + 4_000, &mut bal_s, 6);
    split = AreaGrower::decode(&split.encode()).unwrap();
    out_s.extend(split.step(GROWER_PERIOD_MS * 2 - 4_000, &mut bal_s, 6));

    assert_eq!(out_s, out_w);
    assert_eq!(bal_s, bal_w);
    assert_eq!(split.ticks(), 3);

    let mut bad = [0u8; 25];
    bad[0] = 1;
    bad[17..25].copy_from_slice(&10_001u64.to_le_bytes());
    assert!(AreaGrower::decode(&bad).is_err());
}

#[test]
fn five_sigils_charge_and_haste_round_trips() {
    assert_eq!(sigil_click_cost(SigilKind::Compress.id()), Some(1));
    assert_eq!(sigil_click_cost(SigilKind::Light.id()), Some(1));
    assert_eq!(sigil_click_cost(SigilKind::Grow.id()), Some(5));
    assert_eq!(sigil_click_cost(SigilKind::Water.id()), Some(2));
    assert_eq!(sigil_click_cost(SigilKind::Haste.id()), None);

    let mut bal = 10;
    assert_eq!(apply_sigil_click(SigilKind::Light, &mut bal), Ok(1));
    assert_eq!(apply_sigil_click(SigilKind::Grow, &mut bal), Ok(5));
    assert!(apply_sigil_click(SigilKind::Compress, &mut bal).is_err());
    assert!(apply_sigil_click(SigilKind::Water, &mut bal).is_err());
    assert!(apply_sigil_click(SigilKind::Haste, &mut bal).is_err());
    assert_eq!(apply_compress_sigil(9, &mut bal), Ok((1, 0)));
    assert_eq!(
        apply_water_sigil(&mut bal, true),
        Err(RiteError::Refused("高温区内不可用".into()))
    );
    assert_eq!(apply_water_sigil(&mut bal, false), Ok(()));
    assert_eq!(bal, 1);
    assert_eq!(charge_account(&mut bal, 5), Err(RiteError::Insufficient(4)));
    assert_eq!(bal, 1);

    let mut haste = SigilHaste::default();
    assert!(haste.enable(1).is_err());
    haste.enable(5).unwrap();
    let mut h_bal = 5;
    assert!(haste.step(250, &mut h_bal));
    assert_eq!(h_bal, 5);
    assert_eq!(haste.speed_permille(), 1_200);
    let mut back = SigilHaste::decode(&haste.encode()).unwrap();
    assert_eq!(back, haste);
    assert!(back.step(750, &mut h_bal));
    assert_eq!(h_bal, 3);
    assert!(!back.step(2_000, &mut h_bal));
    assert_eq!(back.speed_permille(), 1_000);
    assert!(SigilHaste::decode(&[1, 1, 1, 0, 0, 0]).is_err());
}
