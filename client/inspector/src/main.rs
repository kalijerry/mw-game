//! 引擎调试器窗口：看时间线录制、找卡顿原因、对比两份录制、看两次运行从哪一刻起不一样。
//!
//! ```text
//! mw-inspector                     打开窗口，列出探针目录里的录制
//! mw-inspector --live              连着正在运行的游戏看实时数据（游戏里按 F9 就是这样启动）
//! mw-inspector [文件] --text       不开窗口，打印给 AI 读的文本；不给文件时向运行中的游戏要
//! mw-inspector 新.mwtrace 旧.mwtrace   打开并对比
//! mw-inspector 结果.mwstates         看 state_check 存下的状态比对
//! mw-inspector 采样.mwprof           看 F3+S 的采样：热点函数、火焰图、汇编
//! mw-inspector 操作.mwop            联机页面：每次操作慢在哪、为什么被拒
//! mw-inspector 操作.mwop --text [键=值…]   同上，可按键值筛操作行
//! mw-inspector 文件 --shot 图.png   不开窗口，画一张图；加 --values 画“数值”那张表
//! ```
//!
//! 与游戏是两个进程，只经录制文件和本机探针往来。
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
#![warn(missing_docs)]

mod alerts;
mod alerts_view;
mod app;
mod bundle;
mod bundle_view;
mod chunks;
mod chunks_view;
mod curves;
mod export;
mod font;
mod inspect;
mod inspect_view;
mod lanes;
mod live;
mod netsim;
mod ops;
mod ops_view;
mod profile;
mod profile_view;
mod source;
mod state;
mod states;
mod strip;
mod tables;
mod theme;
mod ui;
mod view;

use state::State;
use std::path::PathBuf;

fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let mut files: Vec<PathBuf> = Vec::new();
    let mut shot = None;
    let (mut watch, mut text) = (false, false);
    let mut tab = state::Tab::default();
    let mut args = std::env::args_os().skip(1);
    while let Some(a) = args.next() {
        if a == "--live" {
            watch = true;
        } else if a == "--text" {
            text = true;
        } else if a == "--values" {
            tab = state::Tab::Values;
        } else if a == "--shot" {
            shot = Some(PathBuf::from(args.next().ok_or("--shot 后面要跟图片路径")?));
        } else {
            files.push(a.into());
        }
    }
    if text {
        let out = match files.split_first() {
            Some((file, filters)) => match source::load(file)? {
                source::Loaded::Ops(capture) => {
                    let filters: Vec<_> = filters
                        .iter()
                        .map(|f| f.to_string_lossy().into_owned())
                        .collect();
                    ops::text(&capture, &filters)?
                }
                source::Loaded::Chunks(capture) => {
                    let filters: Vec<_> = filters
                        .iter()
                        .map(|f| f.to_string_lossy().into_owned())
                        .collect();
                    chunks::text(&capture, &filters)?
                }
                source::Loaded::Bundle(bundle) => {
                    let filters: Vec<_> = filters
                        .iter()
                        .map(|f| f.to_string_lossy().into_owned())
                        .collect();
                    bundle::text(&bundle, &filters)?
                }
                source::Loaded::Inspect(snapshot) => {
                    let filters: Vec<_> = filters
                        .iter()
                        .map(|f| f.to_string_lossy().into_owned())
                        .collect();
                    inspect::text(&snapshot, &filters)?
                }
                source::Loaded::Trace(time) => export::trace(&time),
                source::Loaded::States(_) => return Err("状态比对暂时不能导出文本".into()),
                source::Loaded::Profile(_) => return Err("采样结果暂时不能导出文本".into()),
            },
            None => live::fetch()?,
        };
        print!("{out}");
        return Ok(());
    }
    let mut state = State::default();
    let mut files = files.into_iter();
    if let Some(new) = files.next() {
        state.open(&new)?;
    }
    if let Some(old) = files.next() {
        state.open_base(&old)?;
    }
    if tab != state::Tab::default() {
        state.tab = tab;
    }
    if watch {
        state.live = Some(live::Live::default());
        state.watching = true;
    }
    match shot {
        Some(path) => app::shot(state, &path),
        None => app::window(state),
    }
}
