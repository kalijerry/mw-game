//! 命令行入口：`mw-autoplay [--mode factory] [--seed N] [--out 报告.md] [--until 里程碑] [--need 里程碑] [--plan 物品] [--save 目录] [--resume] [--loud]`。
//!
//! `--save` 把存档留在这个目录里，另写一份 `places.txt` 记下摆了哪些设备与 `checkpoint.txt` 检查点。
//! 配合 `--resume` 可从已有 `--save` 目录的下一个未完成里程碑续跑。
//! `--need` 指定的里程碑没做到就以失败退出，给每晚自动跑用。

use mw_autoplay::bot::Bot;
use mw_autoplay::goals::GOALS;
use mw_autoplay::goals_factory::FACTORY_GOALS;
use mw_stream::StreamConfig;
use std::time::Instant;

const CHECKPOINT_FILE: &str = "checkpoint.txt";

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let resume = args.iter().any(|a| a == "--resume");
    let kept = args.iter().position(|a| a == "--save");
    let kept = kept.map(|i| args.get(i + 1).ok_or("--save 需要目录"));
    if let Some(dir) = kept.transpose()? {
        let dir = std::path::Path::new(dir);
        if dir.exists() && !resume {
            return Err(format!(
                "存档目录已存在：{}（续跑请加 --resume）",
                dir.display()
            ));
        }
        return play(dir, &args, resume);
    }
    if resume {
        return Err("--resume 需要配合 --save <目录> 使用".into());
    }
    let dir = std::env::temp_dir().join(format!("mw-autoplay-{}", std::process::id()));
    if dir.exists() {
        return Err(format!("临时存档目录已存在：{}", dir.display()));
    }
    let out = play(&dir, &args, false);
    let _ = std::fs::remove_dir_all(&dir);
    out
}

fn load_checkpoint(dir: &std::path::Path) -> usize {
    std::fs::read_to_string(dir.join(CHECKPOINT_FILE))
        .ok()
        .and_then(|s| s.trim().parse::<usize>().ok())
        .unwrap_or(0)
}

fn play(dir: &std::path::Path, args: &[String], resume: bool) -> Result<(), String> {
    let value = |name: &str| {
        let at = args.iter().position(|a| a == name)?;
        args.get(at + 1).cloned()
    };
    let mode = value("--mode").unwrap_or_default();
    let goals = match mode.as_str() {
        "" => GOALS,
        "factory" => FACTORY_GOALS,
        other => return Err(format!("未知 --mode：{other}（支持：factory）")),
    };
    let seed: i64 = value("--seed")
        .map_or(Ok(2026), |s| s.parse())
        .map_err(|_| "种子要是整数")?;
    let cfg = StreamConfig {
        radius_h: 5,
        radius_v: 3,
        ..StreamConfig::default()
    };
    let mut bot = Bot::spawn(dir, seed, cfg)?;
    if let Some(item) = value("--plan") {
        plan(&bot, &item, 0);
        return Ok(());
    }
    bot.diary.loud = args.iter().any(|a| a == "--loud");
    let until = value("--until");
    let out = value("--out");
    let need = value("--need");
    let start_idx = if resume { load_checkpoint(dir) } else { 0 };
    if start_idx > 0 {
        eprintln!("从检查点续跑：跳过已完成的前 {start_idx} 个里程碑");
    }
    let clock = Instant::now();
    for (idx, g) in goals.iter().enumerate().skip(start_idx) {
        bot.kept.clear();
        bot.chasing.clear();
        bot.sense.trips.clear();
        bot.deadline = bot.diary.all.total() + f64::from(g.minutes) * 60.0;
        let mut stuck = None;
        if g.era != "石器" {
            bot.kit();
        }
        for (item, n) in g.items {
            if let Err(e) = bot.get(item, *n) {
                stuck = Some(e);
                break;
            }
        }
        let leg = bot.diary.close(g.era, g.name, stuck);
        let done = leg.stuck.is_none();
        eprintln!(
            "{} {}：{} {}（真实 {:.0} 秒）",
            leg.era,
            leg.name,
            mw_autoplay::diary::clock(leg.tally.total()),
            leg.stuck.as_deref().unwrap_or("做到"),
            clock.elapsed().as_secs_f64()
        );
        // 每段都落盘并更新检查点，中途停掉也可从断点续跑。
        if let Some(path) = &out {
            std::fs::write(path, bot.diary.report(seed))
                .map_err(|e| format!("写不了 {path}：{e}"))?;
        }
        if done {
            let _ = std::fs::write(dir.join(CHECKPOINT_FILE), (idx + 1).to_string());
            let _ = bot.save();
        }
        if until.as_deref() == Some(g.name) {
            break;
        }
    }
    bot.save()?;
    std::fs::write(dir.join("places.txt"), bot.places()).map_err(|e| e.to_string())?;
    if out.is_none() {
        println!("{}", bot.diary.report(seed));
    }
    let Some(need) = need else { return Ok(()) };
    match bot.diary.legs.iter().find(|l| l.name == need) {
        Some(l) => l
            .stuck
            .clone()
            .map_or(Ok(()), |e| Err(format!("没做到“{need}”：{e}"))),
        None => Err(format!("没有走到“{need}”这一步")),
    }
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
