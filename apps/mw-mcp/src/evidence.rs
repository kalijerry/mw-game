//! `mw_evidence` 与 `mw_report_export` 证据包导出与紧凑报告写出辅助。
//!
//! 仅对 `oracle` 与 `dev` 角色开放；`player` 角色硬拒绝。

use crate::launch::Manager;
use mw_telemetry::client;
use serde_json::{json, Value};
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

/// 触发目标探针导出脱敏证据包（`oracle.bundle`）。
pub fn export_evidence(manager: &Manager, args: &Value) -> Result<Value, String> {
    let dir = manager
        .active_dir()
        .ok_or_else(|| "当前没有在线目标，无法导出证据包".to_string())?;
    let mut req = args.as_object().cloned().unwrap_or_default();
    req.insert("cmd".into(), json!("oracle.bundle"));
    let reply = client::ask_at(&dir, Value::Object(req), Duration::from_secs(30))?;
    if reply["ok"] == json!(false) {
        return Err(reply["error"].as_str().unwrap_or("导出证据包失败").into());
    }
    Ok(reply)
}

/// 采集当前在线目标的紧凑报告与预言机摘要并写出 JSON 文件。
pub fn export_report(manager: &Manager, args: &Value) -> Result<Value, String> {
    let dir = manager
        .active_dir()
        .ok_or_else(|| "当前没有在线目标，无法导出报告".to_string())?;
    let report = client::ask_at(&dir, json!({"cmd": "report"}), Duration::from_secs(15))?;
    if report["ok"] == json!(false) {
        return Err(report["error"].as_str().unwrap_or("读取报告失败").into());
    }
    let oracle_status = client::ask_at(
        &dir,
        json!({"cmd": "oracle.status"}),
        Duration::from_secs(5),
    )
    .ok()
    .filter(|v| v["ok"] != json!(false));
    let audio_anomalies = client::ask_at(
        &dir,
        json!({"cmd": "audio.anomalies"}),
        Duration::from_secs(5),
    )
    .ok()
    .filter(|v| v["ok"] != json!(false));
    let base_dir = manager.evidence_dir().unwrap_or(&dir);
    let out_path = resolve_export_path(base_dir, args.get("path").and_then(Value::as_str))?;
    if let Some(parent) = out_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("创建报告目录失败：{e}"))?;
    }
    let payload = json!({
        "ok": true,
        "report": report,
        "oracle_status": oracle_status,
        "audio_anomalies": audio_anomalies,
    });
    let bytes = serde_json::to_vec(&payload).map_err(|e| format!("序列化报告失败：{e}"))?;
    std::fs::write(&out_path, &bytes).map_err(|e| format!("写入报告失败：{e}"))?;
    Ok(json!({
        "ok": true,
        "path": out_path,
        "bytes": bytes.len(),
        "has_oracle": oracle_status.is_some(),
        "has_audio_anomalies": audio_anomalies.is_some(),
    }))
}

/// 解析导出报告路径：拒绝绝对路径越界与 `..` 目录穿越，默认写入 `playtest-report.json`。
pub fn resolve_export_path(base_dir: &Path, raw: Option<&str>) -> Result<PathBuf, String> {
    let Some(raw) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(base_dir.join("playtest-report.json"));
    };
    if raw.contains('\0') {
        return Err("导出路径不能包含空字节".into());
    }
    let rel = Path::new(raw);
    if rel.is_absolute() {
        return Err("导出路径必须为相对证据目录的安全路径，禁止绝对路径".into());
    }
    for comp in rel.components() {
        if matches!(
            comp,
            Component::ParentDir | Component::RootDir | Component::Prefix(_)
        ) {
            return Err(format!("导出路径禁止包含目录穿越：{raw:?}"));
        }
    }
    Ok(base_dir.join(rel))
}
