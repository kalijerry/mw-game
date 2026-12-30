//! 多种子批跑、JSON 往返、分位统计与门禁判定的单元测试。

use super::json::{seed_from_json, seed_to_json, summary_to_json};
use super::report::summary_markdown;
use super::DEFAULT_SEEDS;
use super::{
    build_seed_result, nearest_rank, parse_seeds, summarize, AttemptOutcome, BatchGate, StageMetric,
};

#[test]
fn parse_seeds_handles_default_list_and_errors() {
    assert_eq!(parse_seeds("default").unwrap(), DEFAULT_SEEDS);
    assert_eq!(parse_seeds(" 10, -2, 30 ").unwrap(), vec![10, -2, 30]);
    assert!(parse_seeds("").is_err());
    assert!(parse_seeds("1,abc").is_err());
    assert!(parse_seeds("7,7").is_err());
}

#[test]
fn seed_json_roundtrip_preserves_large_coords_and_escapes() {
    let big = i64::MAX / 4;
    let mut sr = build_seed_result(
        9001,
        "铁粉",
        vec![AttemptOutcome {
            attempt: 1,
            passed: false,
            game_secs: 123.5,
            wall_secs: 45.25,
            stuck_stage: Some("锡矿".to_owned()),
            stuck_reason: Some("路径\"阻塞\"\\换行\n超时\t重试".to_owned()),
            stuck_pos: Some([big, -42, -big]),
            stages: vec![StageMetric {
                era: "石器".to_owned(),
                name: "工作台".to_owned(),
                game_secs: 12.0,
                wall_secs: 3.5,
                done: true,
                stuck: None,
                stuck_pos: None,
                deaths: 0,
                pulled: 0,
            }],
        }],
    );
    sr.know_all = true;
    let encoded = seed_to_json(&sr);
    let decoded = seed_from_json(&encoded).unwrap();
    assert_eq!(decoded.seed, 9001);
    assert_eq!(decoded.target, "铁粉");
    assert!(decoded.know_all);
    assert!(!decoded.passed);
    assert_eq!(decoded.attempts[0].stuck_pos, Some([big, -42, -big]));
    assert_eq!(
        decoded.attempts[0].stuck_reason.as_deref(),
        Some("路径\"阻塞\"\\换行\n超时\t重试")
    );
    assert_eq!(decoded.attempts[0].stages[0].name, "工作台");
    let legacy = encoded.replace("\"know_all\":true,", "");
    assert!(!seed_from_json(&legacy).unwrap().know_all);
}

#[test]
fn nearest_rank_computes_percentiles_and_empty() {
    assert_eq!(nearest_rank(&mut [], 0.5), 0.0);
    let mut vals = vec![50.0, 10.0, 40.0, 20.0, 30.0];
    assert_eq!(nearest_rank(&mut vals, 0.50), 30.0);
    assert_eq!(nearest_rank(&mut vals, 0.99), 50.0);
    assert_eq!(nearest_rank(&mut vals, 1.00), 50.0);
}

#[test]
fn summarize_aggregates_rates_timings_stuck_points_and_gate() {
    let ok_stage = |name: &str, g: f64, w: f64| StageMetric {
        era: "石器".to_owned(),
        name: name.to_owned(),
        game_secs: g,
        wall_secs: w,
        done: true,
        stuck: None,
        stuck_pos: None,
        deaths: 0,
        pulled: 0,
    };
    let s1 = build_seed_result(
        2026,
        "铁粉",
        vec![AttemptOutcome {
            attempt: 1,
            passed: true,
            game_secs: 60.0,
            wall_secs: 10.0,
            stuck_stage: None,
            stuck_reason: None,
            stuck_pos: None,
            stages: vec![ok_stage("工作台", 10.0, 2.0)],
        }],
    );
    let s2 = build_seed_result(
        1337,
        "铁粉",
        vec![
            AttemptOutcome {
                attempt: 1,
                passed: false,
                game_secs: 30.0,
                wall_secs: 5.0,
                stuck_stage: Some("锡矿".to_owned()),
                stuck_reason: Some("超时".to_owned()),
                stuck_pos: Some([120, 64, -80]),
                stages: vec![ok_stage("工作台", 20.0, 4.0)],
            },
            AttemptOutcome {
                attempt: 2,
                passed: true,
                game_secs: 90.0,
                wall_secs: 15.0,
                stuck_stage: None,
                stuck_reason: None,
                stuck_pos: None,
                stages: vec![ok_stage("工作台", 30.0, 6.0)],
            },
        ],
    );
    let gate = BatchGate {
        min_pass_rate: 1.0,
        min_first_try_rate: 0.5,
    };
    let sum = summarize(vec![s1, s2], gate);
    assert!(sum.gate_passed);
    assert_eq!(sum.seeds[0].seed, 1337);
    assert_eq!(sum.total_seeds, 2);
    assert_eq!(sum.passed_seeds, 2);
    assert_eq!(sum.first_try_passed_seeds, 1);
    assert_eq!(sum.stages[0].samples, 3);
    assert_eq!(sum.stages[0].game_p50, 20.0);
    assert_eq!(sum.stages[0].game_max, 30.0);
    assert_eq!(sum.stuck_by_stage.get("锡矿"), Some(&1));
    assert_eq!(sum.stuck_points[0].pos, Some([120, 64, -80]));

    let md = summary_markdown(&sum);
    assert!(md.contains("通过"));
    assert!(md.contains("(120,64,-80)"));
    assert!(summary_to_json(&sum).contains("\"gate_passed\":true"));

    let fail_sum = summarize(
        sum.seeds.clone(),
        BatchGate {
            min_pass_rate: 1.0,
            min_first_try_rate: 0.8,
        },
    );
    assert!(!fail_sum.gate_passed);
}
