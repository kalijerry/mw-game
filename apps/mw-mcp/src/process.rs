//! 目标可执行文件查找与子进程启动/停止辅助函数。

use crate::launch_opts::LaunchOpts;
use mw_playtest::AgentProfile;
use mw_telemetry::client;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
mod wait_for_agent_ready_ops;
pub(crate) use wait_for_agent_ready_ops::spawn_and_wait;
pub(crate) use wait_for_agent_ready_ops::wait_or_kill;

/// 返回目标类型对应的环境变量名与可执行文件基础名。
pub fn target_spec(kind: &str) -> Option<(&'static str, &'static str)> {
    match kind {
        "headless" => Some(("MW_AGENT_BIN", "mw-agent")),
        "desktop" => Some(("MW_GAME_BIN", "mw-game")),
        _ => None,
    }
}

/// 按约定顺序查找目标可执行文件（纯路径判定，便于单测）。
///
/// 查找顺序：环境变量覆盖 → 与 `mw-mcp` 同目录 → `client/target/release` → `client/target/debug`。
pub fn resolve_binary(
    kind: &str,
    env_override: Option<&Path>,
    exe_dir: Option<&Path>,
    cwd: &Path,
    exe_suffix: &str,
) -> Option<PathBuf> {
    let (_, base) = target_spec(kind)?;
    let filename = format!("{base}{exe_suffix}");
    let mut candidates = Vec::new();
    if let Some(p) = env_override {
        candidates.push(p.to_path_buf());
    }
    if let Some(dir) = exe_dir {
        candidates.push(dir.join(&filename));
    }
    candidates.push(cwd.join("client/target/release").join(&filename));
    candidates.push(cwd.join("client/target/debug").join(&filename));
    candidates.into_iter().find(|p| p.is_file())
}

/// 结合当前进程环境与工作目录查找目标可执行文件。
pub(crate) fn find_binary(kind: &str) -> Result<PathBuf, String> {
    let (env_var, _) = target_spec(kind).ok_or_else(|| format!("不支持的目标类型 {kind}"))?;
    let env_override = std::env::var_os(env_var)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from);
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf));
    let cwd = std::env::current_dir().map_err(|e| format!("获取当前目录失败：{e}"))?;
    let suffix = if cfg!(windows) { ".exe" } else { "" };
    resolve_binary(kind, env_override.as_deref(), exe_dir.as_deref(), &cwd, suffix).ok_or_else(
        || {
            format!(
                "找不到 {kind} 可执行文件：已检查环境变量 {env_var}、mw-mcp 同目录、client/target/{{release,debug}}"
            )
        },
    )
}

/// 构造启动目标子进程的命令（屏蔽标准输入输出，避免污染 JSON-RPC 流）。
pub(crate) fn build_command(
    bin: &Path,
    kind: &str,
    dir: &Path,
    args: &Value,
    opts: &LaunchOpts,
) -> Command {
    let mut cmd = Command::new(bin);
    cmd.env("MW_PROBE_DIR", dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if kind == "desktop" {
        cmd.arg("--agent");
        if let Some(save_dir) = args.get("save_dir").and_then(Value::as_str) {
            cmd.env("MW_SAVE_DIR", save_dir);
        }
        match args.get("tier").and_then(Value::as_str) {
            Some("low") => {
                cmd.arg("--low");
            }
            Some("high") => {
                cmd.arg("--high");
            }
            Some("top") => {
                cmd.arg("--top");
            }
            _ => {}
        }
        if args.get("compat").and_then(Value::as_bool) == Some(true) {
            cmd.arg("--compat");
        }
        if let Some(profile) = opts.profile {
            if profile == AgentProfile::Authentic {
                cmd.arg("--playtest");
            }
            cmd.arg(format!("--playtest-profile={}", profile.as_str()));
        }
        if let Some(backend) = opts.backend {
            cmd.arg(format!("--backend={}", backend.as_str()));
        }
        if let Some(clock) = opts.clock {
            cmd.arg(format!("--clock-mode={}", LaunchOpts::clock_str(clock)));
        }
    } else if kind == "headless" {
        if let Some(seed) = args.get("seed").and_then(Value::as_i64) {
            cmd.arg("--seed").arg(seed.to_string());
        }
        if let Some(trial) = args.get("trial").and_then(Value::as_str) {
            cmd.arg("--trial").arg(trial);
        }
        if args.get("creative").and_then(Value::as_bool) == Some(true) {
            cmd.arg("--creative");
        }
        if args.get("flat").and_then(Value::as_bool) == Some(true) {
            cmd.arg("--flat");
        }
        if let Some(world) = args.get("world").and_then(Value::as_str) {
            cmd.arg("--world").arg(world);
        }
        if let Some(profile) = opts.profile {
            cmd.arg(format!("--playtest-profile={}", profile.as_str()));
        }
    }
    if let Some(clock) = opts.clock {
        cmd.env("MW_CLOCK_MODE", LaunchOpts::clock_str(clock));
    }
    if let Some(ev_dir) = &opts.evidence_dir {
        cmd.env("MW_EVIDENCE_DIR", ev_dir);
    }
    if let Some(edge) = opts.max_shot_edge {
        cmd.env("MW_MAX_SHOT_EDGE", edge.to_string());
    }
    if let Some(extra) = args.get("args").and_then(Value::as_array) {
        let mut skip_next = false;
        for item in extra.iter().filter_map(Value::as_str) {
            if skip_next {
                skip_next = false;
                continue;
            }
            if is_protected_flag(item) {
                skip_next = matches!(item, "--clock-mode" | "--playtest-profile" | "--backend");
                continue;
            }
            cmd.arg(item);
        }
    }
    if let Some(envs) = args.get("env").and_then(Value::as_object) {
        for (k, v) in envs {
            if is_protected_env(k) {
                continue;
            }
            if let Some(val) = v.as_str() {
                cmd.env(k, val);
            }
        }
    }
    cmd
}

/// 禁止通过透传 `args` 覆盖已校验的时钟、运行模式与后端参数。
fn is_protected_flag(flag: &str) -> bool {
    matches!(
        flag,
        "--clock-mode" | "--playtest-profile" | "--backend" | "--playtest"
    ) || flag.starts_with("--clock-mode=")
        || flag.starts_with("--playtest-profile=")
        || flag.starts_with("--backend=")
}

/// 禁止通过透传 `env` 覆盖已校验的探针目录、时钟、证据目录与截图上限。
fn is_protected_env(key: &str) -> bool {
    matches!(
        key,
        "MW_PROBE_DIR" | "MW_CLOCK_MODE" | "MW_EVIDENCE_DIR" | "MW_MAX_SHOT_EDGE"
    )
}

/// 轮询等待目标写出有效的 `endpoint.json`，若子进程提前退出则立即返回错误。
pub(crate) fn wait_for_endpoint(
    dir: &Path,
    child: &mut Child,
    timeout: Duration,
) -> Result<client::Endpoint, String> {
    let deadline = Instant::now() + timeout;
    loop {
        if let Ok(ep) = client::discover_at(dir) {
            return Ok(ep);
        }
        if let Ok(Some(status)) = child.try_wait() {
            return Err(format!(
                "子进程提前退出（状态 {status}），未生成 endpoint.json"
            ));
        }
        if Instant::now() >= deadline {
            return Err(format!(
                "等待 {} 秒仍未看到 {}/endpoint.json",
                timeout.as_secs(),
                dir.display()
            ));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}
