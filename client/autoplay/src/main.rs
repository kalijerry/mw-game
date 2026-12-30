//! 命令行入口：`mw-autoplay` 支持单种子试玩、多种子批跑以及 `--aggregate-dir` 汇总门禁。
//!
//! 保留参数：`--seed N`、`--out 报告.md`、`--until 里程碑`、`--need 里程碑`、`--plan 物品`、`--save 目录`、`--loud`。
//! 新增参数：`--seeds default|s1,s2,...`、`--retries N`、`--min-pass-rate R`、`--min-first-try-rate R`、
//! `--json-out 文件.json`、`--aggregate-dir 目录`。
//! `--rate N` 限定最多 N 倍速（默认不限）；`--know-all` 直接读世界数据找料。
//! `--mode factory` 走工业八时代里程碑；`--mode base` 走纯底座（零玩法包）四幕主线试玩；`--resume` 配合 `--save` 从检查点续跑。

mod cli;
mod plan;
mod tree;
mod works_run;

use cli::{
    emit_summary, load_checkpoint, parse_opts, run_aggregate, store_checkpoint, with_temp_dir,
    write_file, Opts,
};
use mw_autoplay::batch::json::seed_to_json;
use mw_autoplay::batch::{build_seed_result, from_diary, AttemptOutcome};
use mw_autoplay::bot::Bot;
use mw_autoplay::goals::GOALS;
use mw_autoplay::goals_factory::{
    needs_factory_vault_order, needs_far_voyage, FACTORY_ENDGAME_GOAL, FACTORY_GOALS,
};
use mw_autoplay::goals_light::{LIGHT_GOALS, LIGHT_ORDER_GOAL};
use mw_autoplay::goals_side::SIDE_GOALS;
use mw_autoplay::goals_sky::sky_goals;
use mw_stream::StreamConfig;
use plan::run_plan;
use std::path::Path;
use std::time::Instant;
use works_run::run_works;

fn default_target(opts: &Opts) -> &str {
    let fallback = if opts.factory {
        FACTORY_ENDGAME_GOAL
    } else if opts.base {
        "通关"
    } else if opts.light || opts.sky {
        LIGHT_ORDER_GOAL
    } else {
        "铁粉"
    };
    opts.need
        .as_deref()
        .or(opts.until.as_deref())
        .unwrap_or(fallback)
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let opts = parse_opts(&args)?;
    if let Some(dir) = &opts.aggregate_dir {
        return run_aggregate(dir, &opts);
    }
    if opts.plan.is_some() {
        let item = opts.plan.as_deref().unwrap();
        return with_temp_dir(opts.seed, 0, |d| {
            run_plan(d, opts.seed, item, opts.light, opts.sky)
        });
    }
    if let Some(names) = &opts.works {
        return run_works(&opts, names);
    }
    if let Some(seeds) = &opts.seeds {
        if opts.save.is_some() {
            return Err("--seeds 批跑模式暂不支持 --save".to_owned());
        }
        return run_batch(seeds, &opts);
    }
    run_single(&opts)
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
    let mut bot = if opts.base {
        Bot::spawn_base(dir, seed, cfg)?
    } else if opts.sky {
        Bot::spawn_sky(dir, seed, cfg)?
    } else if opts.light {
        Bot::spawn_light(dir, seed, cfg)?
    } else {
        Bot::spawn(dir, seed, cfg)?
    };
    bot.diary.loud = opts.loud;
    bot.set_rate(opts.rate);
    bot.sense.all = opts.know_all;
    if opts.peaceful {
        bot.peaceful()?;
    }
    let target = default_target(opts);
    let run_clock = Instant::now();
    let mut start_idx = if opts.resume { load_checkpoint(dir) } else { 0 };
    if opts.base {
        mw_autoplay::base_play::run(
            &mut bot,
            seed,
            opts.until.as_deref(),
            opts.out.as_deref().and_then(Path::to_str),
            run_clock,
            start_idx,
            opts.save.is_some().then_some(dir),
        )?;
        // 持久存档只在已完成的里程碑保存，失败时保留最后一个可恢复的检查点。
        if opts.save.is_none() {
            bot.save()?;
        }
        std::fs::write(dir.join("places.txt"), bot.places()).map_err(|e| e.to_string())?;
        let report = bot.diary.report(seed);
        let outcome = from_diary(
            &bot.diary,
            target,
            attempt,
            run_clock.elapsed().as_secs_f64(),
        );
        return Ok((outcome, report));
    }
    let goals = match (opts.factory, opts.light) {
        _ if opts.side => SIDE_GOALS,
        _ if opts.sky => sky_goals(),
        (true, _) => FACTORY_GOALS,
        (_, true) => LIGHT_GOALS,
        _ => GOALS,
    };
    if let Some(from) = opts.from.as_deref().filter(|_| start_idx == 0) {
        start_idx = bot.start_from(goals, from)?;
    }
    if start_idx > 0 && opts.from.is_none() {
        eprintln!("从检查点续跑：跳过已完成的前 {start_idx} 个里程碑");
    }
    for (idx, g) in goals.iter().enumerate().skip(start_idx) {
        bot.kept.clear();
        bot.pinned.clear();
        bot.chasing.clear();
        bot.sense.trips.clear();
        // 动力站工程要几个小时游戏时间，不算在这个里程碑的时限里。
        // 轻量版和空岛版的电缆能手搓，不用做动力站工程。
        if g.era == "电气" && !opts.light && !opts.sky {
            bot.first_cables()?;
        }
        // 原来的岛摆不下这么多机器，有了刷石机就往外接一片台面，草地留给树。
        if opts.sky && g.era != "起步" && !bot.decked() {
            bot.widen_island()?;
        }
        bot.deadline = bot.diary.all.total() + f64::from(g.minutes) * 60.0;
        let leg_clock = Instant::now();
        let mut stuck = None;
        let mut stuck_pos = None;
        if g.era != "石器" && !opts.sky {
            bot.kit();
        }
        if opts.factory && needs_far_voyage(g.era, g.name) {
            let console = bot.placed("voyage_console").unwrap_or_else(|| bot.cell());
            if let Err(e) = bot.run_far_voyage_step(console, 0) {
                let c = bot.cell();
                stuck = Some(e);
                stuck_pos = Some([c.x, c.y, c.z]);
            }
        }
        if stuck.is_none() {
            if let Err(e) = bot.run_goal_items(g.items, opts.know_all) {
                let c = bot.cell();
                (stuck, stuck_pos) = (Some(e), Some([c.x, c.y, c.z]));
            }
        }
        if stuck.is_none() && (opts.light || opts.sky) && g.name == LIGHT_ORDER_GOAL {
            if let Err(e) = bot.run_first_order() {
                let c = bot.cell();
                (stuck, stuck_pos) = (Some(e), Some([c.x, c.y, c.z]));
            }
        }
        if stuck.is_none() && opts.factory && needs_factory_vault_order(g.era, g.name) {
            if let Err(e) = bot.run_factory_first_order() {
                let c = bot.cell();
                (stuck, stuck_pos) = (Some(e), Some([c.x, c.y, c.z]));
            }
        }
        if stuck.is_none() && opts.factory && g.name == FACTORY_ENDGAME_GOAL {
            if let Err(e) = bot.run_factory_ignition() {
                let c = bot.cell();
                (stuck, stuck_pos) = (Some(e), Some([c.x, c.y, c.z]));
            }
        }
        let leg_wall = leg_clock.elapsed().as_secs_f64();
        let leg = bot
            .diary
            .close_at(g.era, g.name, stuck, stuck_pos, leg_wall);
        let done = leg.stuck.is_none();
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
        // 中途停掉也能从断点续跑。
        if done && opts.save.is_some() {
            store_checkpoint(dir, idx + 1)?;
            bot.save()?;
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
    let target = default_target(opts);
    let mut attempts = Vec::new();
    let mut last_report = String::new();
    for attempt in 1..=opts.retries {
        let (outcome, report) = if let Some(dir) = &opts.save {
            if dir.exists() && !opts.resume {
                return Err(format!(
                    "存档目录已存在：{}（续跑请加 --resume）",
                    dir.display()
                ));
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
    let mut result = build_seed_result(opts.seed, target, attempts);
    result.know_all = opts.know_all;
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
    let target = default_target(opts);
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
        let mut sr = build_seed_result(seed, target, attempts);
        sr.know_all = opts.know_all;
        results.push(sr);
    }
    emit_summary(results, opts)
}
