//! 桌面端 `--bench` 命令行入口：复用 `mw_play::bench`，支持 headless 与 desktop 两种模式。

#[cfg(feature = "factory")]
mod desktop;
#[cfg(feature = "factory")]
mod desktop_run;

use mw_play::bench::parse_args;
#[cfg(feature = "factory")]
use mw_play::bench::{run_headless, to_json, to_markdown, BenchMode};
#[cfg(feature = "factory")]
use std::fs;
#[cfg(feature = "factory")]
use std::path::Path;

#[cfg(feature = "factory")]
fn write_file(path: &Path, content: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
    }
    fs::write(path, content).map_err(|e| format!("写入 {} 失败：{e}", path.display()))
}

pub fn run(
    raw_args: &[std::ffi::OsString],
    compat: bool,
    tier: mw_graphics::voxel::pack::Tier,
    backend: mw_ui::settings::GraphicsBackend,
) -> Result<(), String> {
    let args: Vec<String> = raw_args
        .iter()
        .map(|s| s.to_string_lossy().into_owned())
        .filter(|s| {
            ![
                "--compat", "--low", "--medium", "--high", "--top", "--cinema",
            ]
            .contains(&s.as_str())
        })
        .collect();
    let cfg = parse_args(&args)?;
    #[cfg(feature = "factory")]
    if cfg.mode == BenchMode::Headless {
        let report = run_headless(&cfg, &mw_net_glue::bench::Hosted)?;
        let json = to_json(&report);
        let md = to_markdown(&report);
        if let Some(path) = &cfg.out_json {
            write_file(path, &json)?;
        }
        if let Some(path) = &cfg.out_md {
            write_file(path, &md)?;
        }
        println!("{md}");
        return Ok(());
    }
    #[cfg(feature = "factory")]
    return desktop::run(&cfg, compat, tier, backend);
    #[cfg(not(feature = "factory"))]
    Err(format!(
        "基准需要带工厂内容的构建（{} {compat} {tier:?} {backend:?}）",
        cfg.mode.as_str()
    ))
}
