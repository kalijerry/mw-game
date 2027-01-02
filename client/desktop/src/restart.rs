//! 设置页的“保存并重启”：记下请求，等窗口、存档和设置都收好了，再开一份自己。

use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};

static WANTED: AtomicBool = AtomicBool::new(false);

/// 退出后重新打开游戏。调用方负责存盘并结束窗口循环。
pub(crate) fn request() {
    WANTED.store(true, Ordering::Relaxed);
}

/// 请求过重启就按原来的参数再开一份，在程序正常退出的最后一步调用。
pub(crate) fn relaunch() {
    if !WANTED.swap(false, Ordering::Relaxed) {
        return;
    }
    let started = std::env::current_exe().and_then(|exe| {
        Command::new(exe)
            .args(std::env::args_os().skip(1))
            .stdin(Stdio::null())
            .spawn()
    });
    if let Err(e) = started {
        let message = format!("重新打开游戏失败，请手动启动：{e}");
        crate::diag::log(mw_telemetry::Level::Error, "restart", &message);
        eprintln!("{message}");
    }
}
