//! 自动代玩纯 CPU 公开接口接线测试：覆盖记账到批跑汇总链路、里程碑表约束、
//! 厂房图纸 64 位坐标换算，以及远行/终局/配套模块在远坐标处的联动与确定性。

use mw_autoplay::batch::json::{seed_from_json, seed_to_json, summary_to_json};
use mw_autoplay::batch::report::summary_markdown;
use mw_autoplay::batch::{build_seed_result, from_diary, summarize, BatchGate};
use mw_autoplay::diary::{clock, Diary, Doing};
use mw_autoplay::endgame::{
    parse_factory_victory_notice, EndgamePhase, EndgamePlan, PARTICLE_COLLECTOR, SECTORS_EACH,
    WARP_CHARGE_MS, WARP_FUEL_REQUIRED, WARP_POWER_TIER, WARP_SECTORS,
};
use mw_autoplay::goals::GOALS;
use mw_autoplay::rigs::{is_rig_station, plan_rig_layout, strip_ns};
use mw_autoplay::voyage::{
    plan_capsule_layout, plan_voyage_fuel, VoyagePhase, VoyagePlan, FAR_ROUND_TRIP_FUEL,
};
use mw_autoplay::works::{print_of, to_json as works_to_json, Hall};
use mw_world::{BlockPos, Coord};
use std::collections::BTreeSet;

const HIGH_POS: [Coord; 3] = [i64::MAX / 2, -64, i64::MIN / 2];

fn build_sample_diary(walk_secs: f64, dig_secs: f64, stuck_at: Option<[Coord; 3]>) -> Diary {
    let mut diary = Diary::default();
    diary.doing = Doing::Walk;
    diary.pass(walk_secs);
    diary.all.steps += 12.5;
    diary.all.clicks += 3;
    diary.doing = Doing::Hands;
    diary.pass(5.0);
    diary.note("尝试靠近");
    diary.note("尝试靠近");
    diary.close("石器", "工作台", None);

    diary.doing = Doing::Dig;
    diary.pass(dig_secs);
    diary.all.dug += 4;
    diary.all.clicks += 2;
    diary.doing = Doing::Wait;
    diary.pass(2.0);
    diary.doing = Doing::Fight;
    diary.pass(1.0);
    diary.all.deaths += u32::from(stuck_at.is_some());
    diary.all.pulled += u64::from(stuck_at.is_some());
    diary.close_at(
        "石器",
        "木镐和木斧",
        stuck_at.map(|_| "前方阻挡".to_owned()),
        stuck_at,
        3.5,
    );
    diary
}

#[test]
fn diary_to_batch_pipeline_tracks_deltas_and_high_64bit_coords() {
    let diary = build_sample_diary(10.4, 20.6, Some(HIGH_POS));
    assert_eq!(diary.legs.len(), 2);
    assert_eq!(diary.legs[0].tally.total(), 15.4);
    assert_eq!(diary.legs[0].tally.clicks, 3);
    assert_eq!(diary.legs[1].tally.total(), 23.6);
    assert_eq!(diary.legs[1].tally.clicks, 2);
    assert_eq!(diary.legs[1].tally.dug, 4);
    assert_eq!(diary.legs[1].tally.deaths, 1);
    assert_eq!(diary.legs[1].tally.pulled, 1);
    assert_eq!(diary.notes.get("尝试靠近"), Some(&(15.4, 2)));
    assert_eq!(clock(59.6), "1:00");
    assert_eq!(clock(65.0), "1:05");

    let md = diary.report(2026);
    assert!(md.contains("种子 2026"));
    assert!(md.contains("（共 2 次）"));
    assert!(md.contains(&format!(
        "前方阻挡 @ ({},{},{})",
        HIGH_POS[0], HIGH_POS[1], HIGH_POS[2]
    )));

    let attempt = from_diary(&diary, "木镐和木斧", 1, 9.0);
    assert!(!attempt.passed);
    assert_eq!(attempt.stuck_stage.as_deref(), Some("木镐和木斧"));
    assert_eq!(attempt.stuck_pos, Some(HIGH_POS));
    assert_eq!(attempt.stages.len(), 2);

    let sr = build_seed_result(2026, "木镐和木斧", vec![attempt]);
    let decoded = seed_from_json(&seed_to_json(&sr)).expect("json roundtrip succeeds");
    assert_eq!(decoded, sr);
}

#[test]
fn batch_summarize_is_deterministic_and_orders_stages_by_goals() {
    let mut pass_diary = build_sample_diary(8.0, 12.0, None);
    pass_diary.close("自定义", "额外验收", None);
    let fail_diary = build_sample_diary(14.0, 18.0, Some(HIGH_POS));

    let s_pass = build_seed_result(
        42,
        "木镐和木斧",
        vec![from_diary(&pass_diary, "木镐和木斧", 1, 4.0)],
    );
    let s_fail = build_seed_result(
        7,
        "木镐和木斧",
        vec![from_diary(&fail_diary, "木镐和木斧", 1, 6.0)],
    );

    let gate_pass = BatchGate {
        min_pass_rate: 0.5,
        min_first_try_rate: 0.5,
    };
    let sum_a = summarize(vec![s_pass.clone(), s_fail.clone()], gate_pass);
    let sum_b = summarize(vec![s_fail.clone(), s_pass.clone()], gate_pass);
    assert!(sum_a.gate_passed);
    assert_eq!(summary_to_json(&sum_a), summary_to_json(&sum_b));
    assert_eq!(summary_markdown(&sum_a), summary_markdown(&sum_b));

    let stage_names: Vec<&str> = sum_a.stages.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(stage_names, vec!["工作台", "木镐和木斧", "额外验收"]);

    let gate_fail = BatchGate {
        min_pass_rate: 0.6,
        min_first_try_rate: 0.5,
    };
    let sum_strict = summarize(vec![s_pass, s_fail], gate_fail);
    assert!(!sum_strict.gate_passed);
    assert!(summary_markdown(&sum_strict).contains("未通过"));
    assert_eq!(sum_strict.stuck_points.len(), 1);
    assert_eq!(sum_strict.stuck_points[0].pos, Some(HIGH_POS));
}

#[test]
fn goals_catalog_invariants_across_eras() {
    assert!(!GOALS.is_empty());
    let mut seen_names = BTreeSet::new();
    for g in GOALS {
        assert!(!g.era.is_empty());
        assert!(!g.name.is_empty());
        assert!(g.minutes > 0, "goal {} must have positive budget", g.name);
        assert!(!g.items.is_empty(), "goal {} must require items", g.name);
        assert!(
            seen_names.insert(g.name),
            "duplicate goal name in GOALS: {}",
            g.name
        );
        for (item, count) in g.items {
            assert!(!item.is_empty());
            assert!(*count > 0, "goal {} item {item} must be > 0", g.name);
        }
    }
}

#[test]
fn works_print_lookup_and_hall_at_preserve_64bit_coords() {
    assert!(print_of("__missing_blueprint__").is_err());
    let print = print_of("chip_shop").expect("known hall blueprint");
    let terminal = BlockPos::new(1_000_000_000_000, 64, -2_000_000_000_000);
    let hall = Hall { print, terminal };

    // 图纸上与终端重合的格子应精确映射回终端坐标。
    assert_eq!(hall.at(print.terminal), terminal);
    let shifted = [
        print.terminal[0] + 5,
        print.terminal[1] - 2,
        print.terminal[2] + 9,
    ];
    assert_eq!(
        hall.at(shifted),
        BlockPos::new(terminal.x + 5, terminal.y - 2, terminal.z + 9,)
    );
    assert_eq!(
        works_to_json(1337, &[]),
        r#"{"seed":1337,"attempts":[{"stages":[]}]}"#
    );
}

#[test]
fn cross_module_voyage_endgame_and_rigs_plan_on_far_coords() {
    let origin = BlockPos::new(1_500_000_000_000, 72, -3_000_000_000_000);

    // 远行计划状态机与燃料边界。
    let mut voyage = VoyagePlan::new(origin, 4, 2);
    assert_eq!(voyage.phase, VoyagePhase::PrepareParts);
    voyage.mark_capsule_built();
    assert_eq!(voyage.phase, VoyagePhase::PrepareParts);
    voyage.mark_parts_ready();
    voyage.mark_capsule_built();
    assert!(!voyage.load_fuel(FAR_ROUND_TRIP_FUEL - 1));
    assert_eq!(voyage.phase, VoyagePhase::LoadFuel);
    assert!(voyage.load_fuel(1));
    assert_eq!(voyage.phase, VoyagePhase::LaunchToFar);
    voyage.mark_arrived_far();
    assert!(!voyage.record_ores(3, 1));
    assert_eq!(
        voyage.missing_ores(),
        vec![("ore_tungsten", 1), ("ore_uranium", 1)]
    );
    assert!(voyage.record_ores(1, 1));
    assert_eq!(voyage.phase, VoyagePhase::BuildCargoPort);
    assert!(plan_voyage_fuel(FAR_ROUND_TRIP_FUEL, [0, 0, 0, 79, 1]).is_none());
    let bill = plan_voyage_fuel(FAR_ROUND_TRIP_FUEL, [1, 0, 0, 0, 0]).expect("xenon cell covers");
    assert_eq!(bill.units(), FAR_ROUND_TRIP_FUEL);

    let capsule = plan_capsule_layout(origin);
    assert!(capsule.iter().any(|p| p.pos == origin));
    assert!(is_rig_station(PARTICLE_COLLECTOR));
    let rig_plan = plan_rig_layout(&format!("base:{PARTICLE_COLLECTOR}"), origin)
        .expect("endgame collector has rig spec");
    assert!(rig_plan.iter().all(|p| p.pos != origin));

    // 终局计划状态机：带命名空间前缀的扇区件归一化与充能档位保护。
    let mut endgame = EndgamePlan::new(origin);
    endgame.record_particles(1);
    endgame.record_dense_core(1);
    endgame.record_fuel(WARP_FUEL_REQUIRED);
    endgame.mark_sectors_ready();
    endgame.mark_gate_placed(origin);
    endgame.set_grid_tier(WARP_POWER_TIER - 1);
    assert_eq!(endgame.phase, EndgamePhase::WireTierFivePower);
    endgame.set_grid_tier(WARP_POWER_TIER);
    assert!(!endgame.load_sector("base:not_a_sector"));
    for sector in WARP_SECTORS {
        let namespaced = format!("base:{sector}:north");
        assert_eq!(strip_ns(&namespaced), sector);
        for _ in 0..SECTORS_EACH {
            assert!(endgame.load_sector(&namespaced));
        }
    }
    endgame.load_fuel(WARP_FUEL_REQUIRED);
    assert_eq!(endgame.phase, EndgamePhase::ChargeGate);
    assert!(!endgame.advance_charge(WARP_CHARGE_MS - 1, 100));
    assert!(endgame.advance_charge(1, 101));
    assert_eq!(endgame.phase, EndgamePhase::Victory);
    assert_eq!(endgame.victory_at_ms, Some(101));

    assert_eq!(
        parse_factory_victory_notice("  factory_victory:999:base:medal_warp_gate,  "),
        Some((999, vec!["base:medal_warp_gate".to_owned()]))
    );
    assert_eq!(parse_factory_victory_notice("factory_victory:bad:x"), None);
    assert_eq!(parse_factory_victory_notice("other_notice:1:x"), None);
}
