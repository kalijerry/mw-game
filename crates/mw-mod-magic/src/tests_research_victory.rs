//! 谐场勘测、共振晶、生长、稳态运转计时、图鉴可见性与主线通关判定的单元测试。

use crate::{
    begin_crystal_infusion, check_crystal_layout, check_crystal_stability_min,
    core_research_progress, crystal_requirements, default_guide_entries, evaluate_magic_victory,
    guide_states, guide_states_for_team, missing_for_unlocks, read_nine_zones, research_need,
    unlocks_from_research, HarmonyPlant, MagicVictoryInput, MagicVictoryState, MilestoneTracker,
    StableRunTracker, TeamResearch, ALL_MILESTONE_EVENTS, HARMONY_CROP_MS, HARMONY_SAPLING_MS,
    MAGIC_VICTORY_CRITERIA_COUNT, STABLE_RUN_TARGET_MS, SURVEY_ZONE_COUNT, VICTORY_CORE_RESEARCHES,
};
use mw_magic::magic_essence_research_later::{GuideState, Seed};
use mw_magic::{Essence, Zone, MAX_SIDE};
use mw_runtime::System;
use std::collections::BTreeSet;

fn unlock_all_core(team: &mut TeamResearch) {
    // 一次性登记足够高的样本谐谱，避免逐项手算。
    team.command(
        0,
        b"register base:master_sample rigid 100 flow 100 heat 100 decay 100 tough 100 cast 100 rust 100 steam 100 silt 100 ash 100",
    )
    .unwrap();
    for &id in VICTORY_CORE_RESEARCHES {
        team.command(0, format!("unlock {id}").as_bytes()).unwrap();
    }
}

#[test]
fn survey_reads_all_nine_zones_and_counts_growing() {
    let z_ok = Zone::new(100, 2);
    let mut z_low = Zone::new(100, 0);
    z_low.cur = 20;
    let zones: [Option<&Zone>; SURVEY_ZONE_COUNT] = [
        None,
        Some(&z_ok),
        Some(&z_ok),
        Some(&z_ok),
        Some(&z_low),
        Some(&z_ok),
        Some(&z_ok),
        Some(&z_ok),
        Some(&z_ok),
    ];
    let report = read_nine_zones(&zones);
    assert_eq!(report.surveyed_count, 8);
    assert_eq!(report.growing_count, 7);
    assert!(!report.all_nine_present());
    assert_eq!(report.center().unwrap().cur, 20);
    assert_eq!(report.energy_cost, 0);

    let full = [Some(&z_ok); SURVEY_ZONE_COUNT];
    let full_report = read_nine_zones(&full);
    assert!(full_report.all_nine_present());
    assert_eq!(full_report.growing_count, SURVEY_ZONE_COUNT);

    // 接近 u64::MAX 时按 u128 比较不因饱和误判为可生长（20% < 25%）。
    let mut z_huge = Zone::new(u64::MAX, 0);
    z_huge.cur = u64::MAX / 5;
    assert_eq!(
        read_nine_zones(&[Some(&z_huge); SURVEY_ZONE_COUNT]).growing_count,
        0
    );
}

#[test]
fn crystal_stability_unlocks_and_guide_visibility_work() {
    let need = crystal_requirements();
    assert_eq!(need[Essence::Tough], 10);
    assert_eq!(need[Essence::Cast], 10);

    let mut bad_side: [Option<&str>; MAX_SIDE] = [None; MAX_SIDE];
    bad_side[0] = Some("glass");
    assert!(!check_crystal_layout(&bad_side).ok());
    assert!(!check_crystal_stability_min(&bad_side).ok());
    assert!(begin_crystal_infusion(&bad_side).is_err());

    let mut good_side: [Option<&str>; MAX_SIDE] = [None; MAX_SIDE];
    good_side[0] = Some("glass");
    good_side[4] = Some("glass");
    assert!(check_crystal_layout(&good_side).ok());
    assert!(begin_crystal_infusion(&good_side).is_ok());

    let mut team = TeamResearch::default();
    let entries = default_guide_entries();
    let locked = guide_states_for_team(&entries, &team);
    assert!(matches!(locked[0].1, GuideState::Locked { .. }));
    let unlocks_empty = unlocks_from_research(&team);
    assert_eq!(
        missing_for_unlocks(&unlocks_empty, &["base:research_alloy"]),
        vec!["base:research_alloy"]
    );

    unlock_all_core(&mut team);
    let unlocks = unlocks_from_research(&team);
    assert!(missing_for_unlocks(&unlocks, VICTORY_CORE_RESEARCHES).is_empty());
    let opened = guide_states(&entries, &unlocks, &BTreeSet::new());
    assert!(opened.iter().all(|(_, st)| matches!(st, GuideState::Open)));
}

#[test]
fn harmony_plant_growth_pauses_low_field_and_split_matches_whole() {
    let z_ok = Zone::new(100, 1);
    let mut z_low = Zone::new(100, 0);
    z_low.cur = 24;

    let mut sapling = HarmonyPlant::sapling();
    assert!(!sapling.step(60_000, &z_low));
    assert_eq!(sapling.grown_ms(), 0);
    assert!(sapling.harvest_yield().is_none());
    assert!(sapling.step(HARMONY_SAPLING_MS, &z_ok));
    assert_eq!(sapling.harvest_yield(), Some((1, None)));

    let mut whole = HarmonyPlant::crop(Seed::Blaze);
    assert!(whole.step(HARMONY_CROP_MS, &z_ok));

    let mut split = HarmonyPlant::crop(Seed::Blaze);
    assert!(!split.step(HARMONY_CROP_MS / 3, &z_ok));
    assert!(!split.step(5_000, &z_low));
    assert!(split.step(HARMONY_CROP_MS - HARMONY_CROP_MS / 3, &z_ok));
    assert_eq!(split.grown_ms(), whole.grown_ms());
    assert_eq!(split.harvest_yield(), Some((2, Some((Essence::Heat, 1)))));

    // 已累计进度时传入超大 dt 不得溢出或回绕。
    let mut huge = HarmonyPlant::sapling();
    assert!(!huge.step(1_000, &z_ok));
    assert!(huge.step(u64::MAX, &z_ok));
    assert_eq!(huge.grown_ms(), HARMONY_SAPLING_MS);
}

#[test]
fn stable_run_resets_on_warp_fires_once_and_round_trips() {
    let mut whole = StableRunTracker::new();
    assert_eq!(whole.target_ms(), STABLE_RUN_TARGET_MS);
    assert!(!whole.step(1_000, 0));
    assert!(!whole.step(1_000, 1));
    assert_eq!(whole.run_ms(), 0);
    assert!(whole.step(STABLE_RUN_TARGET_MS, 0));
    assert!(whole.reached());
    assert!(!whole.step(5_000, 0));
    // 达标后再失稳：计时清零但里程碑已达成状态保留。
    assert!(!whole.step(0, 2));
    assert!(whole.reached());
    assert_eq!(whole.run_ms(), 0);

    let mut custom = StableRunTracker::with_target(1_000).unwrap();
    assert!(!custom.step(400, 0));
    let mut back = StableRunTracker::decode(&custom.encode()).unwrap();
    assert_eq!(back, custom);
    assert!(back.step(600, 0));
    assert!(!back.step(100, 0));
    assert_eq!(StableRunTracker::decode(&back.encode()).unwrap(), back);
    assert!(StableRunTracker::with_target(0).is_err());

    let mut bad = back.encode();
    bad[17] = 2;
    assert!(StableRunTracker::decode(&bad).is_err());

    // 拒绝 !reached && run_ms == target_ms 的畸形存档。
    let mut deadlock = vec![1u8];
    deadlock.extend(STABLE_RUN_TARGET_MS.to_le_bytes());
    deadlock.extend(STABLE_RUN_TARGET_MS.to_le_bytes());
    deadlock.push(0);
    assert!(StableRunTracker::decode(&deadlock).is_err());

    // 已累计时长后传入超大 dt 不得溢出或回绕。
    let mut huge_run = StableRunTracker::new();
    assert!(!huge_run.step(1_000, 0));
    assert!(huge_run.step(u64::MAX, 0));
    assert!(huge_run.reached());
    assert_eq!(huge_run.run_ms(), STABLE_RUN_TARGET_MS);

    let mut ms_tracker = MilestoneTracker::default();
    for ev in ALL_MILESTONE_EVENTS {
        assert!(ms_tracker.record(ev).is_some());
        assert!(ms_tracker.record(ev).is_none());
    }
    assert!(ms_tracker.all_done());
}

#[test]
fn victory_core_list_valid_fires_once_and_survives_reload() {
    let mut sorted = VICTORY_CORE_RESEARCHES.to_vec();
    sorted.sort_unstable();
    let count = sorted.len();
    sorted.dedup();
    assert_eq!(sorted.len(), count);
    for &id in VICTORY_CORE_RESEARCHES {
        assert!(research_need(id).is_some(), "缺少核心研究需求: {id}");
    }

    let mut team = TeamResearch::default();
    unlock_all_core(&mut team);
    assert_eq!(core_research_progress(&team), (count, count));

    let z_ok = Zone::new(100, 1);
    let survey = read_nine_zones(&[Some(&z_ok); SURVEY_ZONE_COUNT]);
    let mut milestones = MilestoneTracker::default();
    for ev in ALL_MILESTONE_EVENTS {
        milestones.record(ev);
    }
    let mut stable = StableRunTracker::with_target(100).unwrap();
    assert!(stable.step(100, 0));

    let mut input = MagicVictoryInput::default()
        .with_research(&team)
        .with_survey(&survey)
        .with_milestones(&milestones)
        .with_stable_run(&stable);
    input.crystal_infused = true;
    input.life_core_tier = 3;
    input.high_rituals_done = 0;

    let mut state = MagicVictoryState::default();
    let r_pending = evaluate_magic_victory(&input);
    assert!(!r_pending.all_met());
    assert!(state.observe(&r_pending, 1_000).is_none());
    assert_eq!(state.completed_count(), 4);

    input.high_rituals_done = 1;
    let r_done = evaluate_magic_victory(&input);
    assert!(r_done.all_met());
    let settled = state.observe(&r_done, 2_500).unwrap();
    assert_eq!(settled.settled_at_ms, 2_500);
    assert_eq!(settled.completed_count, MAGIC_VICTORY_CRITERIA_COUNT);

    // 读档重读与后续条件回落都不改变通关状态，且不重复触发。
    let reloaded = MagicVictoryState::decode(&state.encode()).unwrap();
    assert_eq!(reloaded, state);
    let mut after = reloaded;
    let dropped = evaluate_magic_victory(&MagicVictoryInput::default());
    assert!(after.observe(&dropped, 9_999).is_none());
    let snap = after.snapshot(dropped);
    assert!(snap.settled);
    assert_eq!(snap.settled_at_ms, Some(2_500));
    assert_eq!(snap.completed_count, MAGIC_VICTORY_CRITERIA_COUNT);
    assert_eq!(snap.total_count, MAGIC_VICTORY_CRITERIA_COUNT);

    // 畸形与不一致存档必须拒绝。
    assert!(MagicVictoryState::decode(&[1, 1, 0b0_1111, 1, 0, 0, 0, 0, 0, 0, 0, 0]).is_err());
    assert!(MagicVictoryState::decode(&[1, 0, 0b1_1111, 0]).is_err());
    assert!(MagicVictoryState::decode(&[1, 0, 0b0_0001, 1, 0, 0, 0, 0, 0, 0, 0, 0]).is_err());
    assert!(MagicVictoryState::decode(&[1, 0, 0b10_0000, 0]).is_err());
    let mut extra = state.encode();
    extra.push(0);
    assert!(MagicVictoryState::decode(&extra).is_err());
}
