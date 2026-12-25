//! 命令行入口：`mw-autoplay` 支持单种子试玩、多种子批跑以及 `--aggregate-dir` 汇总门禁。
//!
//! 保留参数：`--seed N`、`--out 报告.md`、`--until 里程碑`、`--need 里程碑`、`--plan 物品`、`--save 目录`、`--loud`。
//! 新增参数：`--seeds default|s1,s2,...`、`--retries N`、`--min-pass-rate R`、`--min-first-try-rate R`、
//! `--json-out 文件.json`、`--aggregate-dir 目录`。

mod cli;

use cli::{emit_summary, parse_opts, run_aggregate, with_temp_dir, write_file, Opts};
use mw_autoplay::batch::json::seed_to_json;
use mw_autoplay::batch::{build_seed_result, from_diary, AttemptOutcome};
use mw_autoplay::bot::Bot;
use mw_autoplay::goals::GOALS;
use mw_stream::StreamConfig;
use std::path::Path;
use std::time::Instant;

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let opts = parse_opts(&args)?;
    if let Some(dir) = &opts.aggregate_dir {
        return run_aggregate(dir, &opts);
    }
    if opts.plan.is_some() {
        let item = opts.plan.as_deref().unwrap();
        return with_temp_dir(opts.seed, 0, |d| run_plan(d, opts.seed, item));
    }
    if let Some(seeds) = &opts.seeds {
        if opts.save.is_some() {
            return Err("--seeds 批跑模式暂不支持 --save".to_owned());
        }
        return run_batch(seeds, &opts);
    }
    run_single(&opts)
}

fn run_plan(dir: &Path, seed: i64, item: &str) -> Result<(), String> {
    let cfg = StreamConfig {
        radius_h: 5,
        radius_v: 3,
        ..StreamConfig::default()
    };
    let bot = Bot::spawn(dir, seed, cfg)?;
    plan(&bot, item, 0);
    Ok(())
}

fn run_attempt(
    dir: &Path,
    seed: i64,
    attempt: u32,
    opts: &Opts,
) -> Result<(AttemptOutcome, String), String> {
    let cfg = StreamConfig {
        radius_h: 5,
        radius_v: 3,
        ..StreamConfig::default()
    };
    let mut bot = Bot::spawn(dir, seed, cfg)?;
    bot.diary.loud = opts.loud;
    let target = opts
        .need
        .as_deref()
        .or(opts.until.as_deref())
        .unwrap_or("铁粉");
    let run_clock = Instant::now();
    for g in GOALS {
        bot.kept.clear();
        bot.chasing.clear();
        bot.sense.trips.clear();
        bot.deadline = bot.diary.all.total() + f64::from(g.minutes) * 60.0;
        let leg_clock = Instant::now();
        let mut stuck = None;
        let mut stuck_pos = None;
        if g.era != "石器" {
            bot.kit();
        }
        for (item, n) in g.items {
            if let Err(e) = bot.get(item, *n) {
                let c = bot.cell();
                stuck = Some(e);
                stuck_pos = Some([c.x, c.y, c.z]);
                break;
            }
        }
        let leg_wall = leg_clock.elapsed().as_secs_f64();
        let leg = bot
            .diary
            .close_at(g.era, g.name, stuck, stuck_pos, leg_wall);
        eprintln!(
            "{} {}：{} {}（真实 {:.0} 秒）",
            leg.era,
            leg.name,
            mw_autoplay::diary::clock(leg.tally.total()),
            leg.stuck.as_deref().unwrap_or("做到"),
            run_clock.elapsed().as_secs_f64()
        );
        if let Some(path) = &opts.out {
            write_file(path, &bot.diary.report(seed))?;
        }
        if opts.until.as_deref() == Some(g.name) {
            break;
        }
    }
    bot.save()?;
    std::fs::write(dir.join("places.txt"), bot.places()).map_err(|e| e.to_string())?;
    let report = bot.diary.report(seed);
    let outcome = from_diary(
        &bot.diary,
        target,
        attempt,
        run_clock.elapsed().as_secs_f64(),
    );
    Ok((outcome, report))
}

fn run_single(opts: &Opts) -> Result<(), String> {
    if opts.save.is_some() && opts.retries > 1 {
        return Err("--save 仅支持 --retries 1".to_owned());
    }
    let target = opts
        .need
        .as_deref()
        .or(opts.until.as_deref())
        .unwrap_or("铁粉");
    let mut attempts = Vec::new();
    let mut last_report = String::new();
    for attempt in 1..=opts.retries {
        let (outcome, report) = if let Some(dir) = &opts.save {
            if dir.exists() {
                return Err(format!("存档目录已存在：{}", dir.display()));
            }
            run_attempt(dir, opts.seed, attempt, opts)?
        } else {
            with_temp_dir(opts.seed, attempt, |d| {
                run_attempt(d, opts.seed, attempt, opts)
            })?
        };
        let passed = outcome.passed;
        attempts.push(outcome);
        last_report = report;
        if passed {
            break;
        }
    }
    if opts.out.is_none() {
        println!("{last_report}");
    }
    let result = build_seed_result(opts.seed, target, attempts);
    if let Some(path) = &opts.json_out {
        write_file(path, &seed_to_json(&result))?;
    }
    if let Some(need) = &opts.need {
        if !result.passed {
            let reason = result
                .attempts
                .last()
                .and_then(|a| a.stuck_reason.as_deref())
                .unwrap_or("未到达目标");
            return Err(format!("没做到“{need}”：{reason}"));
        }
    }
    Ok(())
}

fn run_batch(seeds: &[i64], opts: &Opts) -> Result<(), String> {
    let target = opts
        .need
        .as_deref()
        .or(opts.until.as_deref())
        .unwrap_or("铁粉");
    let mut results = Vec::new();
    for &seed in seeds {
        let mut attempts = Vec::new();
        for attempt in 1..=opts.retries {
            let (outcome, _) =
                with_temp_dir(seed, attempt, |d| run_attempt(d, seed, attempt, opts))?;
            let passed = outcome.passed;
            attempts.push(outcome);
            if passed {
                break;
            }
        }
        results.push(build_seed_result(seed, target, attempts));
    }
    emit_summary(results, opts)
}

/// 打印一样东西的最省做法树。
fn plan(bot: &Bot, item: &str, depth: usize) {
    let pad = "  ".repeat(depth);
    let best = bot.book.ways(item).iter().min_by(|a, b| {
        bot.book
            .way_cost(&bot.items, a)
            .total_cmp(&bot.book.way_cost(&bot.items, b))
    });
    let Some(w) = best else {
        println!("{pad}{item}：没有来源");
        return;
    };
    println!(
        "{pad}{item}（约 {:.0} 秒）← {:?}",
        bot.book.cost(item),
        w.how
    );
    if depth < 12 {
        for (k, n) in &w.inputs {
            println!("{pad}  ×{n}");
            plan(bot, k, depth + 1);
        }
    }
}
