//! `mw-showcase`：生成展示测试世界。
//!
//! ```text
//! mw-showcase --out DIR [--seed N] [--run-ms MS] [--commit TEXT]
//! mw-showcase --check-coverage
//! ```
//! 生成结果：`DIR/world/` 是可直接拖进游戏 `worlds/` 目录的存档，`DIR/ZONES.md` 是分区说明。
//! 任一单元验证失败或存在未覆盖的玩法包时以非零状态退出。

use mw_play::{PackConfig, VoxelGame, WorldProfile};
use mw_scene::voxel::models::Models;
use mw_showcase::{coverage, ctx, factory, report};
use mw_stream::StreamConfig;
use mw_worldgen::FLAT_PRESET;
use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str =
    "mw-showcase --out DIR [--seed N] [--run-ms MS] [--commit TEXT] | --check-coverage";

struct Opts {
    out: Option<PathBuf>,
    seed: i64,
    run_ms: u64,
    commit: String,
    check_only: bool,
}

fn parse() -> Result<Opts, String> {
    let mut o = Opts {
        out: None,
        seed: 1,
        run_ms: 30_000,
        commit: "本地".into(),
        check_only: false,
    };
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        let mut value = || args.next().ok_or_else(|| format!("{flag} 缺少参数"));
        match flag.as_str() {
            "--out" => o.out = Some(value()?.into()),
            "--seed" => o.seed = value()?.parse().map_err(|_| "--seed 需要整数")?,
            "--run-ms" => o.run_ms = value()?.parse().map_err(|_| "--run-ms 需要整数")?,
            "--commit" => o.commit = value()?,
            "--check-coverage" => o.check_only = true,
            _ => return Err(format!("未知参数 {flag}\n{USAGE}")),
        }
    }
    Ok(o)
}

fn cfg() -> StreamConfig {
    StreamConfig {
        radius_h: 3,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    }
}

fn open(dir: &std::path::Path, seed: i64) -> Result<VoxelGame, String> {
    VoxelGame::open_with_preset(
        &Models::default(),
        Some(dir.to_path_buf()),
        seed,
        cfg(),
        WorldProfile::stable(),
        PackConfig::default(),
        FLAT_PRESET,
    )
}

fn run() -> Result<bool, String> {
    let o = parse()?;
    let packs = PackConfig::default();
    let cov = coverage::check(&packs)?;
    for (id, why) in &cov.pending {
        println!("pending {id}：{why}");
    }
    for id in &cov.missing {
        println!("FAIL 玩法包 {id} 没有展示分区，也没有登记暂缓（client/showcase/pending.txt）");
    }
    for id in &cov.stale {
        println!("FAIL pending.txt 里的 {id} 已有分区或已不存在，请删掉这一行");
    }
    if o.check_only || !cov.ok() {
        return Ok(cov.ok());
    }
    let out = o.out.ok_or(USAGE)?;
    let world = out.join("world");
    let _ = std::fs::remove_dir_all(&out);
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let mut game = open(&world, o.seed)?;
    let (mut zone, placed) = factory::build(&mut game, o.run_ms)?;
    game.save()?;
    drop(game);
    // 重新打开存档，确认运转的工厂随存档保存，读回后还在继续产出。
    let mut game = open(&world, o.seed)?;
    let mut before = Vec::new();
    for (cell, at) in &placed {
        ctx::goto(&mut game, *at)?;
        before.push(factory::outputs(&mut game, cell, *at).values().sum::<u32>());
    }
    ctx::advance_ms(&mut game, 20_000);
    for ((cell, at), b) in placed.iter().zip(&before) {
        let line = factory::verify(&mut game, cell, *at, *b);
        zone.lines.push(format!("读档后继续：{line}"));
    }
    game.save()?;
    drop(game);
    let pending: Vec<String> = cov
        .pending
        .iter()
        .map(|(i, w)| format!("{i}：{w}"))
        .collect();
    let text = report::render(&o.commit, std::slice::from_ref(&zone), &pending);
    std::fs::write(out.join("ZONES.md"), &text).map_err(|e| e.to_string())?;
    for l in &zone.lines {
        println!("{l}");
    }
    Ok(!zone.failed())
}

fn main() -> ExitCode {
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
