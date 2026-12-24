//! F9：启动随游戏分发的调试器程序，并让它直接连到本进程。
//!
//! 调试器放在游戏程序同一个目录。已经开着就经它的标准输入让它到前台。

use std::io::Write;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;

static CHILD: Mutex<Option<Child>> = Mutex::new(None);

/// 打不开的原因。
pub enum Fail {
    /// 开发者工具没开。
    Off,
    /// 游戏目录里没有调试器程序。
    Missing(PathBuf),
    Spawn(std::io::Error),
}

fn program() -> PathBuf {
    let name = format!("mw-inspector{}", std::env::consts::EXE_SUFFIX);
    std::env::current_exe()
        .ok()
        .and_then(|p| Some(p.parent()?.join(&name)))
        .unwrap_or_else(|| name.into())
}

/// 调试器是否还开着。
pub fn running() -> bool {
    CHILD
        .lock()
        .is_ok_and(|mut c| c.as_mut().is_some_and(|c| matches!(c.try_wait(), Ok(None))))
}

/// 打开调试器；已经开着就让它到前台。`enabled` 是开发者工具是否开着。
pub fn open(enabled: bool) -> Result<(), Fail> {
    if running() {
        if let Ok(mut child) = CHILD.lock() {
            if let Some(input) = child.as_mut().and_then(|c| c.stdin.as_mut()) {
                // 写不进去说明它正在退出，下次按键会重新启动。
                let _ = input.write_all(b"focus\n").and_then(|()| input.flush());
            }
        }
        return Ok(());
    }
    if !enabled {
        return Err(Fail::Off);
    }
    let (addr, token) = crate::probe::endpoint().ok_or(Fail::Off)?;
    let path = program();
    if !path.is_file() {
        return Err(Fail::Missing(path));
    }
    // 地址和令牌走环境变量：命令行别的用户看得到。
    let child = Command::new(&path)
        .arg("--live")
        .env("MW_PROBE_ADDR", addr)
        .env("MW_PROBE_TOKEN", token)
        .env("MW_PROBE_DIR", mw_telemetry::probe::default_dir())
        .stdin(Stdio::piped())
        .spawn()
        .map_err(Fail::Spawn)?;
    if let Ok(mut slot) = CHILD.lock() {
        *slot = Some(child);
    }
    Ok(())
}
