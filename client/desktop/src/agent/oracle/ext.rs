//! 旁路预言机 `oracle.*` 探针扩展实现（零游戏操作命令）。

use super::{oracle_hub, redact_json};
use crate::agent::{replay, shot_ring};
use mw_playtest::{AgentProfile, CMD_PREFIX_ORACLE};
use mw_telemetry::control::Extension;
use serde_json::{json, Value};

pub(super) struct OracleExt;

impl Extension for OracleExt {
    fn tools(&self) -> Value {
        let obj = json!({"type": "object", "properties": {}});
        let page = json!({"type": "object", "properties": {"since": {"type": "integer"}, "limit": {"type": "integer"}}});
        let lim = json!({"type": "object", "properties": {"limit": {"type": "integer"}}});
        let bnd = json!({"type": "object", "properties": {"session_id": {"type": "string"}, "mission_id": {"type": "string"}}});
        let specs = [
            (
                "oracle.status",
                "预言机状态",
                "只读查询异常、回放与截图环状态。",
                obj,
                true,
            ),
            (
                "oracle.events",
                "预言机事件",
                "增量只读查询脱敏异常事件。",
                page.clone(),
                true,
            ),
            (
                "oracle.replay",
                "回放快照",
                "只读拉取脱敏 JSONL 回放条目。",
                page,
                true,
            ),
            (
                "oracle.shots",
                "截图元数据",
                "只读列出截图突发环元数据。",
                lim,
                true,
            ),
            (
                "oracle.bundle",
                "导出证据包",
                "写出脱敏证据目录并生成清单。",
                bnd,
                false,
            ),
        ];
        Value::Array(
            specs
                .into_iter()
                .map(|(n, t, d, s, ro)| {
                    json!({"name": n, "title": t, "description": d, "inputSchema": s, "readOnly": ro})
                })
                .collect(),
        )
    }

    fn handle(&self, req: &Value) -> Option<Value> {
        let cmd = req
            .get("cmd")
            .and_then(Value::as_str)?
            .strip_prefix(CMD_PREFIX_ORACLE)?;
        let hub = oracle_hub().lock().ok()?;
        let since = req.get("since").and_then(Value::as_u64).unwrap_or(0);
        let limit = req
            .get("limit")
            .and_then(Value::as_u64)
            .unwrap_or(100)
            .min(1000) as usize;
        let str_or = |k, d| req.get(k).and_then(Value::as_str).unwrap_or(d);
        match cmd {
            "status" => Some(hub.status_json()),
            "events" => Some(
                json!({"ok": true, "events": hub.events_since(since, limit), "dropped": hub.dropped}),
            ),
            "replay" => {
                let tok = hub.tokens();
                let entries: Vec<_> = replay::global_since(since, limit)
                    .into_iter()
                    .map(|e| redact_json(&e.to_json_value(), &tok))
                    .collect();
                Some(json!({"ok": true, "entries": entries}))
            }
            "shots" => Some(json!({"ok": true, "shots": shot_ring::global_metadata(limit)})),
            "bundle" => {
                let p = req
                    .get("profile")
                    .and_then(Value::as_str)
                    .and_then(AgentProfile::parse)
                    .unwrap_or_else(crate::agent::profile::active_profile);
                let clock_mode = hub.effective_clock_mode();
                Some(
                    hub.write_current_bundle(
                        str_or("session_id", "session"),
                        str_or("mission_id", "playtest"),
                        p,
                        clock_mode,
                    )
                    .unwrap_or_else(|e| json!({"ok": false, "error": e})),
                )
            }
            _ => None,
        }
    }
}
