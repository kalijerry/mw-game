//! 在干净本地权威服务上按游戏时间重放 `.mwbundle` 中的现场切片与命令流。
//!
//! 用法：
//! `cargo run --manifest-path network/Cargo.toml --locked --example bundle_replay -- 现场包.mwbundle`
//!
//! 返回码：0 一致，1 出错，3 不一致。
//! 范围说明：本示例只重放服务端命令与状态域；画面逐帧一致不在本单范围。

mod runner;

use anyhow::{bail, Context, Result};
use mw_optrace::bundle;
use mw_optrace::bundle::replay::{extract_from, format_report};
use std::path::PathBuf;
use std::process::ExitCode;

fn run(path: &PathBuf) -> Result<bool> {
    let bytes = std::fs::read(path).with_context(|| format!("读取 {} 失败", path.display()))?;
    let snap = bundle::decode(&bytes).with_context(|| format!("解码 {} 失败", path.display()))?;
    let Some(replay) = extract_from(&snap).context("解码重放载荷失败")? else {
        bail!("{} 未包含 MWREPLAY 现场重放载荷", path.display());
    };
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .context("创建运行时失败")?;
    let outcome = rt.block_on(runner::replay_bundle(&replay))?;
    print!(
        "{}",
        format_report(&outcome.comparison, outcome.domain_summary.as_deref())
    );
    Ok(outcome.matched())
}

fn main() -> ExitCode {
    let Some(arg) = std::env::args_os().nth(1) else {
        eprintln!("用法：bundle_replay <现场包.mwbundle>");
        return ExitCode::FAILURE;
    };
    match run(&PathBuf::from(arg)) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(3),
        Err(e) => {
            eprintln!("{e:#}");
            ExitCode::FAILURE
        }
    }
}
