//! 多世界种子批跑指标、阶段耗时分布（P50 / P99 / 最大值）、卡死点统计与门禁判定。

pub mod json;
mod json_parse;
pub mod report;
#[cfg(test)]
mod tests;
pub mod types;

pub use types::*;

use crate::diary::Diary;
use crate::goals::GOALS;
use std::collections::{BTreeMap, BTreeSet};

/// 解析 `--seeds` 参数：`default` 或逗号分隔的唯一整数列表。
pub fn parse_seeds(spec: &str) -> Result<Vec<i64>, String> {
    let trimmed = spec.trim();
    if trimmed.eq_ignore_ascii_case("default") {
        return Ok(DEFAULT_SEEDS.to_vec());
    }
    if trimmed.is_empty() {
        return Err("种子列表不能为空".to_owned());
    }
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for part in trimmed.split(',') {
        let s = part.trim();
        let seed: i64 = s.parse().map_err(|_| format!("无效种子：{s}"))?;
        if !seen.insert(seed) {
            return Err(format!("重复种子：{seed}"));
        }
        out.push(seed);
    }
    Ok(out)
}

/// 从单局 [`Diary`] 构建一次尝试的结构化结果。
pub fn from_diary(diary: &Diary, target: &str, attempt: u32, wall_secs: f64) -> AttemptOutcome {
    let stages: Vec<StageMetric> = diary
        .legs
        .iter()
        .map(|l| StageMetric {
            era: l.era.clone(),
            name: l.name.clone(),
            game_secs: l.tally.total(),
            wall_secs: l.wall_secs,
            done: l.stuck.is_none(),
            stuck: l.stuck.clone(),
            stuck_pos: l.stuck_pos,
            deaths: l.tally.deaths,
            pulled: l.tally.pulled,
        })
        .collect();
    let target_leg = diary.legs.iter().find(|l| l.name == target);
    let passed = target_leg.is_some_and(|l| l.stuck.is_none());
    let (stuck_stage, stuck_reason, stuck_pos) = if passed {
        (None, None, None)
    } else if let Some(l) = diary.legs.iter().find(|l| l.stuck.is_some()) {
        (Some(l.name.clone()), l.stuck.clone(), l.stuck_pos)
    } else {
        (
            diary.legs.last().map(|l| l.name.clone()),
            Some("未到达目标".to_owned()),
            diary.legs.last().and_then(|l| l.stuck_pos),
        )
    };
    AttemptOutcome {
        attempt,
        passed,
        game_secs: diary.all.total(),
        wall_secs,
        stuck_stage,
        stuck_reason,
        stuck_pos,
        stages,
    }
}

/// 把同一世界种子的多次尝试汇总为 [`SeedResult`]。
pub fn build_seed_result(seed: i64, target: &str, attempts: Vec<AttemptOutcome>) -> SeedResult {
    let first_try_passed = attempts.first().is_some_and(|a| a.passed);
    let passed = attempts.iter().any(|a| a.passed);
    SeedResult {
        seed,
        target: target.to_owned(),
        know_all: false,
        passed,
        first_try_passed,
        attempts,
    }
}

/// 最近秩分位计算（`p` 取值 `0.0..=1.0`）；空切片返回 `0.0`。
pub fn nearest_rank(values: &mut [f64], p: f64) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    values.sort_by(f64::total_cmp);
    let clamped = p.clamp(0.0, 1.0);
    let rank = ((values.len() as f64) * clamped).ceil().max(1.0) as usize;
    values[rank.min(values.len()) - 1]
}

/// 汇总多个世界种子的结果并判定门禁。
pub fn summarize(mut seeds: Vec<SeedResult>, gate: BatchGate) -> BatchSummary {
    seeds.sort_by_key(|s| s.seed);
    let total_seeds = seeds.len();
    let passed_seeds = seeds.iter().filter(|s| s.passed).count();
    let first_try_passed_seeds = seeds.iter().filter(|s| s.first_try_passed).count();
    let ratio = |n: usize| {
        if total_seeds == 0 {
            0.0
        } else {
            n as f64 / total_seeds as f64
        }
    };
    let pass_rate = ratio(passed_seeds);
    let first_try_rate = ratio(first_try_passed_seeds);
    let gate_passed = total_seeds > 0
        && pass_rate + 1e-9 >= gate.min_pass_rate
        && first_try_rate + 1e-9 >= gate.min_first_try_rate;

    let mut stage_buckets: BTreeMap<String, (String, Vec<f64>, Vec<f64>)> = BTreeMap::new();
    let mut stuck_by_stage: BTreeMap<String, usize> = BTreeMap::new();
    let mut stuck_points = Vec::new();
    for sr in &seeds {
        for att in &sr.attempts {
            for st in &att.stages {
                if st.done {
                    let e = stage_buckets
                        .entry(st.name.clone())
                        .or_insert_with(|| (st.era.clone(), Vec::new(), Vec::new()));
                    e.1.push(st.game_secs);
                    e.2.push(st.wall_secs);
                }
            }
            if !att.passed {
                let stage = att.stuck_stage.as_deref().unwrap_or("未知").to_owned();
                *stuck_by_stage.entry(stage.clone()).or_default() += 1;
                stuck_points.push(StuckPoint {
                    seed: sr.seed,
                    attempt: att.attempt,
                    stage,
                    reason: att.stuck_reason.as_deref().unwrap_or("失败").to_owned(),
                    pos: att.stuck_pos,
                });
            }
        }
    }

    let mut stages = Vec::new();
    let mut push_dist = |name: String, (era, mut g, mut w): (String, Vec<f64>, Vec<f64>)| {
        stages.push(StageTimingDist {
            era,
            name,
            samples: g.len(),
            game_p50: nearest_rank(&mut g, 0.50),
            game_p99: nearest_rank(&mut g, 0.99),
            game_max: nearest_rank(&mut g, 1.00),
            wall_p50: nearest_rank(&mut w, 0.50),
            wall_p99: nearest_rank(&mut w, 0.99),
            wall_max: nearest_rank(&mut w, 1.00),
        });
    };
    for g in GOALS {
        if let Some(bucket) = stage_buckets.remove(g.name) {
            push_dist(g.name.to_owned(), bucket);
        }
    }
    for (name, bucket) in stage_buckets {
        push_dist(name, bucket);
    }

    BatchSummary {
        total_seeds,
        passed_seeds,
        first_try_passed_seeds,
        pass_rate,
        first_try_rate,
        gate,
        gate_passed,
        seeds,
        stages,
        stuck_by_stage,
        stuck_points,
    }
}
