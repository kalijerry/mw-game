//! `mw-autoplay` 命令行参数解析、临时目录、文件读写与汇总门禁输出。

use mw_autoplay::batch::json::{seed_from_json, summary_to_json};
use mw_autoplay::batch::report::summary_markdown;
use mw_autoplay::batch::{parse_seeds, summarize, BatchGate, SeedResult};
use std::path::{Path, PathBuf};

pub(crate) struct Opts {
    pub(crate) seed: i64,
    pub(crate) seeds: Option<Vec<i64>>,
    pub(crate) retries: u32,
    pub(crate) until: Option<String>,
    pub(crate) need: Option<String>,
    pub(crate) plan: Option<String>,
    pub(crate) save: Option<PathBuf>,
    pub(crate) out: Option<PathBuf>,
    pub(crate) json_out: Option<PathBuf>,
    pub(crate) aggregate_dir: Option<PathBuf>,
    pub(crate) gate: BatchGate,
    pub(crate) loud: bool,
    /// `--know-all`：直接读载入的世界找矿、树和动物。
    pub(crate) know_all: bool,
    /// `--peaceful`：和平难度开局。
    pub(crate) peaceful: bool,
    /// `--mode factory` 时走工业八时代里程碑表。
    pub(crate) factory: bool,
    /// `--mode side` 时走支线量时表。
    pub(crate) side: bool,
    /// `--mode base` 时走纯底座（零玩法包）四幕主线试玩。
    pub(crate) base: bool,
    /// `--edition light` 时开轻量版世界，走轻量版里程碑表。
    pub(crate) light: bool,
    /// `--edition sky` 时开空岛版世界。
    pub(crate) sky: bool,
    /// 从 `--save` 目录里的检查点续跑。
    pub(crate) resume: bool,
    /// 成品开局：前面里程碑的东西直接发下来，从这个里程碑做起。
    pub(crate) from: Option<String>,
    /// 最多按几倍速跑；不给就能多快就多快。
    pub(crate) rate: Option<f64>,
    /// 在超平坦世界里照这张厂房图纸建一座厂。
    pub(crate) works: Option<String>,
}

fn flag_val<'a>(args: &'a [String], name: &str) -> Result<Option<&'a str>, String> {
    match args.iter().position(|a| a == name) {
        Some(i) => args
            .get(i + 1)
            .map(|s| Some(s.as_str()))
            .ok_or_else(|| format!("{name} 需要参数")),
        None => Ok(None),
    }
}

fn parse_rate(args: &[String], name: &str, default: f64) -> Result<f64, String> {
    let Some(raw) = flag_val(args, name)? else {
        return Ok(default);
    };
    let v: f64 = raw
        .parse()
        .map_err(|_| format!("{name} 要是 0..=1 之间的数"))?;
    if !v.is_finite() || !(0.0..=1.0).contains(&v) {
        return Err(format!("{name} 须在 0.0..=1.0 范围内：{raw}"));
    }
    Ok(v)
}

fn parse_speed(args: &[String]) -> Result<Option<f64>, String> {
    let Some(raw) = flag_val(args, "--rate")? else {
        return Ok(None);
    };
    match raw.parse::<f64>() {
        Ok(v) if v.is_finite() && v >= 0.1 => Ok(Some(v)),
        _ => Err(format!("--rate 要是不小于 0.1 的倍数：{raw}")),
    }
}

pub(crate) fn parse_opts(args: &[String]) -> Result<Opts, String> {
    let seed = flag_val(args, "--seed")?
        .map_or(Ok(2026), str::parse)
        .map_err(|_| "种子要是整数".to_owned())?;
    let seeds = flag_val(args, "--seeds")?.map(parse_seeds).transpose()?;
    let default_retries = if seeds.is_some() { 2 } else { 1 };
    let retries: u32 = flag_val(args, "--retries")?
        .map_or(Ok(default_retries), str::parse)
        .map_err(|_| "--retries 要是正整数".to_owned())?;
    if retries == 0 {
        return Err("--retries 至少为 1".to_owned());
    }
    let gate = BatchGate {
        min_pass_rate: parse_rate(args, "--min-pass-rate", BatchGate::default().min_pass_rate)?,
        min_first_try_rate: parse_rate(
            args,
            "--min-first-try-rate",
            BatchGate::default().min_first_try_rate,
        )?,
    };
    let side = flag_val(args, "--mode")? == Some("side");
    let (factory, base) = match flag_val(args, "--mode")? {
        None | Some("side") => (false, false),
        Some("factory") => (true, false),
        Some("base") => (false, true),
        Some(other) => return Err(format!("未知 --mode：{other}（支持：factory、base、side）")),
    };
    let sky = flag_val(args, "--edition")? == Some("sky");
    let light = match flag_val(args, "--edition")?.filter(|e| *e != "sky") {
        None | Some("full") => false,
        Some("light") => true,
        Some(other) => return Err(format!("未知 --edition：{other}（支持：full、light）")),
    };
    if light && (factory || base || side) {
        return Err("--edition light 不能和 --mode 一起用".to_owned());
    }
    let resume = args.iter().any(|a| a == "--resume");
    let save = flag_val(args, "--save")?.map(PathBuf::from);
    if resume && save.is_none() {
        return Err("--resume 需要配合 --save <目录> 使用".to_owned());
    }
    if base && seeds.is_some() {
        return Err("--mode base 暂不支持 --seeds 批跑".to_owned());
    }
    Ok(Opts {
        factory,
        side,
        base,
        light,
        sky,
        resume,
        from: flag_val(args, "--from")?.map(str::to_owned),
        rate: parse_speed(args)?,
        works: flag_val(args, "--works")?.map(str::to_owned),
        seed,
        seeds,
        retries,
        until: flag_val(args, "--until")?.map(str::to_owned),
        need: flag_val(args, "--need")?.map(str::to_owned),
        plan: flag_val(args, "--plan")?.map(str::to_owned),
        save,
        out: flag_val(args, "--out")?.map(PathBuf::from),
        json_out: flag_val(args, "--json-out")?.map(PathBuf::from),
        aggregate_dir: flag_val(args, "--aggregate-dir")?.map(PathBuf::from),
        gate,
        loud: args.iter().any(|a| a == "--loud"),
        know_all: args.iter().any(|a| a == "--know-all"),
        peaceful: args.iter().any(|a| a == "--peaceful"),
    })
}

pub(crate) fn with_temp_dir<R>(
    seed: i64,
    attempt: u32,
    f: impl FnOnce(&Path) -> Result<R, String>,
) -> Result<R, String> {
    let dir = std::env::temp_dir().join(format!(
        "mw-autoplay-{}-{seed}-{attempt}",
        std::process::id()
    ));
    if dir.exists() {
        return Err(format!("临时存档目录已存在：{}", dir.display()));
    }
    let out = f(&dir);
    let _ = std::fs::remove_dir_all(&dir);
    out
}

pub(crate) fn write_file(path: &Path, body: &str) -> Result<(), String> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("创建目录 {} 失败：{e}", parent.display()))?;
    }
    std::fs::write(path, body).map_err(|e| format!("写不了 {}：{e}", path.display()))
}

fn collect_json_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let entries =
        std::fs::read_dir(dir).map_err(|e| format!("读目录 {} 失败：{e}", dir.display()))?;
    for entry in entries {
        let path = entry.map_err(|e| e.to_string())?.path();
        if path.is_dir() {
            collect_json_files(&path, out)?;
        } else if path.extension().is_some_and(|e| e == "json")
            && path.file_name().is_some_and(|n| n != "summary.json")
        {
            out.push(path);
        }
    }
    Ok(())
}

pub(crate) fn run_aggregate(dir: &Path, opts: &Opts) -> Result<(), String> {
    let mut files = Vec::new();
    collect_json_files(dir, &mut files)?;
    files.sort();
    let mut results: Vec<SeedResult> = Vec::new();
    for path in files {
        let text = std::fs::read_to_string(&path)
            .map_err(|e| format!("读不了 {}：{e}", path.display()))?;
        results.push(seed_from_json(&text).map_err(|e| format!("{}：{e}", path.display()))?);
    }
    emit_summary(results, opts)
}

pub(crate) fn emit_summary(results: Vec<SeedResult>, opts: &Opts) -> Result<(), String> {
    let sum = summarize(results, opts.gate);
    let md = summary_markdown(&sum);
    match &opts.out {
        Some(path) => write_file(path, &md)?,
        None => println!("{md}"),
    }
    if let Some(path) = &opts.json_out {
        write_file(path, &summary_to_json(&sum))?;
    }
    if !sum.gate_passed {
        return Err(format!(
            "多种子门禁未通过：通过率 {:.1}%（阈值 {:.1}%），首次成功率 {:.1}%（阈值 {:.1}%）",
            sum.pass_rate * 100.0,
            sum.gate.min_pass_rate * 100.0,
            sum.first_try_rate * 100.0,
            sum.gate.min_first_try_rate * 100.0
        ));
    }
    Ok(())
}

const CHECKPOINT_FILE: &str = "checkpoint.txt";

/// 已做完的里程碑数；没有检查点就从头来。
pub(crate) fn load_checkpoint(dir: &Path) -> usize {
    std::fs::read_to_string(dir.join(CHECKPOINT_FILE))
        .ok()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(0)
}

pub(crate) fn store_checkpoint(dir: &Path, done: usize) -> Result<(), String> {
    write_file(&dir.join(CHECKPOINT_FILE), &done.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn argv(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn allows_factory_mode_with_seeds_batch() {
        let opts = parse_opts(&argv(&[
            "--mode",
            "factory",
            "--seeds",
            "101,202,303",
            "--need",
            "终局通关",
        ]))
        .expect("factory batch must parse");
        assert!(opts.factory);
        assert_eq!(opts.seeds.as_deref(), Some(&[101, 202, 303][..]));
        assert_eq!(opts.need.as_deref(), Some("终局通关"));
        assert_eq!(opts.retries, 2);
    }

    #[test]
    fn allows_factory_mode_with_default_seeds() {
        let opts = parse_opts(&argv(&["--mode", "factory", "--seeds", "default"]))
            .expect("default seeds must parse");
        assert!(opts.factory);
        assert!(opts.seeds.as_ref().is_some_and(|s| !s.is_empty()));
    }

    #[test]
    fn base_uses_its_own_target_and_accepts_one_seed() {
        let opts = parse_opts(&argv(&["--mode", "base", "--seed", "42"])).unwrap();
        assert!(opts.base && !opts.factory);
        assert_eq!(super::super::default_target(&opts), "通关");
        assert!(parse_opts(&argv(&["--mode", "base", "--seeds", "42,43"])).is_err());
    }

    #[test]
    fn light_edition_has_its_own_target_and_excludes_modes() {
        let opts = parse_opts(&argv(&["--edition", "light", "--seeds", "default"])).unwrap();
        assert!(opts.light);
        assert_eq!(super::super::default_target(&opts), "第一次自动下单");
        assert!(parse_opts(&argv(&["--edition", "light", "--mode", "factory"])).is_err());
        assert!(parse_opts(&argv(&["--edition", "other"])).is_err());
    }

    #[test]
    fn rejects_unknown_mode_and_resume_without_save() {
        assert!(parse_opts(&argv(&["--mode", "other"])).is_err());
        assert!(parse_opts(&argv(&["--mode", "factory", "--resume"])).is_err());
    }
}
