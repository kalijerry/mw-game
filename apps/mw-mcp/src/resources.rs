//! 只读 MCP `resources`：暴露试玩剧本清单与最新截图序列 manifest。
//!
//! 严格按 [`McpRole`] 隔离：`player` 仅可见剧本清单，不可读取预言机截图突发环元数据；
//! `oracle` 与 `dev` 可同时读取剧本清单与最新截图序列 manifest。

use crate::launch::Manager;
use mw_playtest::McpRole;
use mw_telemetry::client;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// 试玩剧本清单资源 URI。
pub const URI_MISSIONS: &str = "mw://playtest/missions";
/// 最新截图序列 manifest 资源 URI。
pub const URI_SHOTS_MANIFEST: &str = "mw://playtest/shots/manifest";

/// 返回指定角色可见的只读资源清单。
pub fn list_resources(role: McpRole) -> Vec<Value> {
    let mut items = vec![json!({
        "uri": URI_MISSIONS,
        "name": "playtest-missions",
        "title": "试玩剧本清单",
        "description": "只读列出内置真实玩家试玩任务剧本及其运行模式与时钟约束。",
        "mimeType": "application/json",
    })];
    if role != McpRole::Player {
        items.push(json!({
            "uri": URI_SHOTS_MANIFEST,
            "name": "shots-manifest",
            "title": "最新截图序列清单",
            "description": "只读返回最新截图突发环或证据包中的脱敏截图序列元数据。",
            "mimeType": "application/json",
        }));
    }
    items
}

/// 读取指定 URI 的只读资源内容，返回 MCP `resources/read` 的 `result` 对象。
pub fn read_resource(manager: &Manager, uri: &str) -> Result<Value, String> {
    let role = manager.role();
    let payload = match uri {
        URI_MISSIONS => read_missions_manifest(),
        URI_SHOTS_MANIFEST => {
            if role == McpRole::Player {
                return Err("player 角色禁止读取截图突发环 manifest".into());
            }
            read_shots_manifest(manager)
        }
        other => return Err(format!("未知资源 URI：{other}")),
    };
    let text = serde_json::to_string(&payload).unwrap_or_default();
    Ok(json!({
        "contents": [{
            "uri": uri,
            "mimeType": "application/json",
            "text": text,
        }]
    }))
}

fn missions_dir() -> PathBuf {
    std::env::var_os("MW_MISSIONS_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("tools/playtest/missions"))
}

fn read_missions_manifest() -> Value {
    let dir = missions_dir();
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok().map(|entry| entry.path()))
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("json"))
        .collect();
    files.sort();
    let mut missions = Vec::new();
    for path in files {
        let Ok(raw) = std::fs::read_to_string(&path) else {
            continue;
        };
        let Ok(v) = serde_json::from_str::<Value>(&raw) else {
            continue;
        };
        missions.push(json!({
            "id": v["id"],
            "title": v["title"],
            "profile": v["profile"],
            "clock_mode": v["clock_mode"],
            "multiplayer": v["multiplayer"],
            "perf_sensitive": v["perf_sensitive"],
            "seed": v["seed"],
            "checkpoints": v["checkpoints"],
            "file": path.file_name().and_then(|n| n.to_str()),
        }));
    }
    json!({
        "count": missions.len(),
        "missions": missions,
    })
}

fn read_shots_manifest(manager: &Manager) -> Value {
    if let Some(dir) = manager.active_dir() {
        if let Ok(reply) = client::ask_at(
            &dir,
            json!({"cmd": "oracle.shots", "limit": 64}),
            Duration::from_secs(5),
        ) {
            if reply["ok"] != json!(false) {
                return json!({
                    "source": "oracle.shots",
                    "shots": reply.get("shots").cloned().unwrap_or_else(|| json!([])),
                });
            }
        }
        if let Some(found) = read_latest_bundle_manifest(&dir) {
            return found;
        }
    }
    if let Some(ev_dir) = manager.evidence_dir() {
        if let Some(found) = read_latest_bundle_manifest(ev_dir) {
            return found;
        }
    }
    json!({
        "source": "none",
        "shots": [],
    })
}

fn read_latest_bundle_manifest(base: &Path) -> Option<Value> {
    let direct = base.join("manifest.json");
    if direct.is_file() {
        let raw = std::fs::read_to_string(&direct).ok()?;
        let v: Value = serde_json::from_str(&raw).ok()?;
        return Some(json!({
            "source": "evidence_manifest",
            "shots": v.get("shots").cloned().unwrap_or_else(|| json!([])),
            "session_id": v.get("session_id"),
            "mission_id": v.get("mission_id"),
        }));
    }
    let bundles = base.join("bundles");
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(&bundles)
        .ok()?
        .filter_map(|e| e.ok().map(|entry| entry.path()))
        .filter(|p| p.join("manifest.json").is_file())
        .collect();
    dirs.sort();
    let newest = dirs.pop()?;
    let raw = std::fs::read_to_string(newest.join("manifest.json")).ok()?;
    let v: Value = serde_json::from_str(&raw).ok()?;
    Some(json!({
        "source": "bundle_manifest",
        "shots": v.get("shots").cloned().unwrap_or_else(|| json!([])),
        "session_id": v.get("session_id"),
        "mission_id": v.get("mission_id"),
    }))
}
