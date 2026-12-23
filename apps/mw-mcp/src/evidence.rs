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
    let canon_base = std::fs::canonicalize(base_dir)
        .map_err(|e| format!("无法规范化证据目录 {}：{e}", base_dir.display()))?;
    if let Some(parent) = out_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("创建报告目录失败：{e}"))?;
        let canon_parent = std::fs::canonicalize(parent)
            .map_err(|e| format!("无法规范化报告目录 {}：{e}", parent.display()))?;
        if !canon_parent.starts_with(&canon_base) {
            return Err("导出报告父目录超出证据目录边界".into());
        }
    }
    ensure_no_symlink_escape(&canon_base, &out_path)?;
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

/// 解析导出报告路径：拒绝绝对路径、`..` 目录穿越与任何符号链接逃逸。
///
/// 默认写入 `base_dir/playtest-report.json`。
pub fn resolve_export_path(base_dir: &Path, raw: Option<&str>) -> Result<PathBuf, String> {
    std::fs::create_dir_all(base_dir)
        .map_err(|e| format!("创建证据目录失败 {}：{e}", base_dir.display()))?;
    let canon_base = std::fs::canonicalize(base_dir)
        .map_err(|e| format!("无法规范化证据目录 {}：{e}", base_dir.display()))?;
    let Some(raw) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        let out = canon_base.join("playtest-report.json");
        ensure_no_symlink_escape(&canon_base, &out)?;
        return Ok(out);
    };
    if raw.contains('\0') {
        return Err("导出路径不能包含空字节".into());
    }
    let rel = Path::new(raw);
    if rel.is_absolute() {
        return Err("导出路径必须为相对证据目录的安全路径，禁止绝对路径".into());
    }
    let mut cur = canon_base.clone();
    for comp in rel.components() {
        match comp {
            Component::Normal(seg) => {
                cur.push(seg);
                ensure_no_symlink_escape(&canon_base, &cur)?;
            }
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(format!("导出路径禁止包含目录穿越：{raw:?}"));
            }
        }
    }
    if cur == canon_base {
        return Err("导出路径不能指向证据目录本身".into());
    }
    Ok(cur)
}

/// 校验目标（若已存在）不是符号链接，且规范化后仍位于 `canon_base` 之内。
fn ensure_no_symlink_escape(canon_base: &Path, target: &Path) -> Result<(), String> {
    match std::fs::symlink_metadata(target) {
        Ok(meta) => {
            if meta.file_type().is_symlink() {
                return Err(format!(
                    "导出路径禁止经过或指向符号链接：{}",
                    target.display()
                ));
            }
            let canon = std::fs::canonicalize(target)
                .map_err(|e| format!("无法规范化导出路径 {}：{e}", target.display()))?;
            if !canon.starts_with(canon_base) {
                return Err(format!("导出路径逃逸出证据目录边界：{}", target.display()));
            }
            Ok(())
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("检查导出路径失败 {}：{e}", target.display())),
    }
}
