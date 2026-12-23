//! 目标发现列表格式化与停止目标解析辅助函数。

use crate::launch::ManagedTarget;
use crate::process::wait_or_kill;
use crate::server::{self, ManagedServer};
use mw_telemetry::client;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::Duration;

const STOP_GRACE_MS: u64 = 3_000;

/// 构建 `mw_targets` 返回的 JSON 列表（含受管代理、独立服务端及默认目录实例）。
pub(crate) fn format_target_list(
    targets: &[ManagedTarget],
    servers: &[ManagedServer],
    active: Option<&Path>,
) -> Value {
    let mut rows = Vec::new();
    for t in targets {
        let ep = client::discover_at(&t.dir).ok();
        rows.push(json!({
            "dir": t.dir,
            "pid": t.pid(),
            "online": ep.is_some(),
            "managed": true,
            "kind": ep.as_ref().and_then(|e| e.kind.clone()).unwrap_or_else(|| t.kind.clone()),
            "addr": ep.as_ref().map(|e| e.addr.as_str()),
            "control": ep.as_ref().is_some_and(|e| e.control),
            "profile": ep.as_ref().and_then(|e| e.profile.as_deref()),
            "current": active == Some(t.dir.as_path()),
        }));
    }
    server::append_target_rows(servers, &mut rows);
    let default = mw_telemetry::probe::default_dir();
    if !targets.iter().any(|t| t.dir == default) {
        if let Ok(ep) = client::discover_at(&default) {
            rows.push(json!({
                "dir": default,
                "kind": ep.kind,
                "pid": ep.pid,
                "addr": ep.addr,
                "control": ep.control,
                "profile": ep.profile,
                "online": true,
                "managed": false,
                "current": active == Some(default.as_path()),
            }));
        }
    }
    json!({"ok": true, "current": active, "targets": rows})
}

/// 根据 `target` 参数（缺省、`"current"`、目录路径或目标类型）解析要停止的探针目录。
pub(crate) fn resolve_stop_target(
    targets: &[ManagedTarget],
    current: Option<&Path>,
    spec: Option<&str>,
) -> Result<PathBuf, String> {
    match spec {
        None | Some("current") => current
            .map(Path::to_path_buf)
            .or_else(|| targets.last().map(|t| t.dir.clone()))
            .ok_or_else(|| "当前没有可停止的目标".into()),
        Some(s) => {
            let p = PathBuf::from(s);
            if targets.iter().any(|t| t.dir == p) || p.join("endpoint.json").is_file() {
                return Ok(p);
            }
            let hits: Vec<&ManagedTarget> = targets.iter().filter(|t| t.kind == s).collect();
            match hits.as_slice() {
                [one] => Ok(one.dir.clone()),
                [] => Err(format!("找不到目标 {s}")),
                _ => Err(format!("存在多个 {s} 目标，请改用探针目录路径指定")),
            }
        }
    }
}

/// 停止指定探针目录对应的进程（先发 `agent.quit`，超时后强杀）。
pub(crate) fn stop_managed_target(
    targets: &mut Vec<ManagedTarget>,
    dir: &Path,
) -> (Option<Value>, bool) {
    let quit_reply = client::ask_at(dir, json!({"cmd": "agent.quit"}), Duration::from_secs(5)).ok();
    let killed = targets
        .iter()
        .position(|t| t.dir == dir)
        .is_some_and(|pos| {
            let mut target = targets.remove(pos);
            wait_or_kill(target.child_mut(), Duration::from_millis(STOP_GRACE_MS))
        });
    (quit_reply, killed)
}

/// 结束所有受管代理子进程并清理服务端列表。
pub(crate) fn shutdown_targets(targets: &mut Vec<ManagedTarget>, servers: &mut Vec<ManagedServer>) {
    for mut target in std::mem::take(targets) {
        let _ = client::ask_at(
            &target.dir,
            json!({"cmd": "agent.quit"}),
            Duration::from_millis(800),
        );
        wait_or_kill(target.child_mut(), Duration::from_millis(1_500));
    }
    server::shutdown_all(servers);
}
