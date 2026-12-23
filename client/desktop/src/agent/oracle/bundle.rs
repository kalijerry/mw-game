//! 脱敏证据包构建器：执行 `<HOME>` 与探针令牌脱敏、文件数/容量封顶并产出 `EvidenceManifest`。

use crate::agent::replay::ReplayRecorder;
use crate::agent::shot_ring::ShotRing;
use mw_playtest::{AgentProfile, ClockMode, EvidenceManifest, OracleEvent};
use mw_telemetry::crash::redact_user_paths;
use serde_json::Value;
use std::fs;
use std::path::Path;

/// 脱敏后的令牌占位符。
pub const REDACTED_TOKEN: &str = "<REDACTED_TOKEN>";

/// 证据目录容量与文件数上限。
#[derive(Clone, Copy, Debug)]
pub struct BundleLimits {
    /// 目录允许写出的最大文件数（含 `manifest.json`）。
    pub max_files: usize,
    /// 目录允许写出的最大总字节数。
    pub max_total_bytes: u64,
    /// 单个文本或清单文件允许的最大字节数。
    pub max_single_file_bytes: u64,
}

impl Default for BundleLimits {
    fn default() -> Self {
        Self {
            max_files: 64,
            max_total_bytes: 32 * 1024 * 1024,
            max_single_file_bytes: 8 * 1024 * 1024,
        }
    }
}

/// 写出证据目录所需的只读快照输入。
pub struct BundleInput<'a> {
    /// 会话标识。
    pub session_id: &'a str,
    /// 关联任务标识。
    pub mission_id: &'a str,
    /// 试玩运行模式。
    pub profile: AgentProfile,
    /// 生效的时钟模式。
    pub clock_mode: ClockMode,
    /// 可选确定性回放录制环。
    pub replay: Option<&'a ReplayRecorder>,
    /// 预言机异常事件列表。
    pub events: &'a [OracleEvent],
    /// 可选日志文本行列表。
    pub logs: &'a [String],
    /// 可选截图突发环。
    pub shot_ring: Option<&'a ShotRing>,
    /// 需要额外抹除的探针令牌或秘密串。
    pub extra_tokens: &'a [&'a str],
    /// 容量与文件数限制。
    pub limits: BundleLimits,
}

fn is_sensitive_key(key: &str) -> bool {
    matches!(
        key.to_ascii_lowercase().as_str(),
        "token" | "probe_token" | "auth_token" | "api_key" | "secret" | "password"
    )
}

/// 对纯文本执行用户主目录脱敏与探针令牌剔除。
pub fn redact_text(input: &str, tokens: &[&str]) -> String {
    let mut out = redact_user_paths(input);
    for tok in tokens.iter().filter(|t| !t.is_empty()) {
        out = out.replace(tok, REDACTED_TOKEN);
    }
    let mut cleaned = String::with_capacity(out.len());
    let mut rest = out.as_str();
    while let Some((vs, ve)) = find_token_kv(rest) {
        cleaned.push_str(&rest[..vs]);
        cleaned.push_str(REDACTED_TOKEN);
        rest = &rest[ve..];
    }
    cleaned.push_str(rest);
    cleaned
}

fn find_token_kv(s: &str) -> Option<(usize, usize)> {
    let (lower, bytes) = (s.to_ascii_lowercase(), s.as_bytes());
    for needle in ["\"token\":", "\"probe_token\":", "token="] {
        let mut from = 0;
        while let Some(rel) = lower[from..].find(needle) {
            let mut vs = from + rel + needle.len();
            if needle.ends_with(':') {
                while vs < bytes.len() && bytes[vs].is_ascii_whitespace() {
                    vs += 1;
                }
                if bytes.get(vs) != Some(&b'"') {
                    from = vs.max(from + rel + 1);
                    continue;
                }
                vs += 1;
            }
            let mut ve = vs;
            while ve < bytes.len()
                && !matches!(
                    bytes[ve],
                    b'"' | b'\'' | b' ' | b'\t' | b'\r' | b'\n' | b',' | b';' | b'&' | b'}' | b')'
                )
            {
                ve += 1;
            }
            if ve > vs && &s[vs..ve] != REDACTED_TOKEN {
                return Some((vs, ve));
            }
            from = ve.max(from + rel + 1);
        }
    }
    None
}

/// 递归脱敏 JSON 值中的敏感字段、用户主目录路径与探针令牌。
pub fn redact_json(value: &Value, tokens: &[&str]) -> Value {
    match value {
        Value::String(s) => Value::String(redact_text(s, tokens)),
        Value::Array(items) => Value::Array(items.iter().map(|v| redact_json(v, tokens)).collect()),
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(k, v)| {
                    let cv = if is_sensitive_key(k) {
                        Value::String(REDACTED_TOKEN.into())
                    } else {
                        redact_json(v, tokens)
                    };
                    (redact_text(k, tokens), cv)
                })
                .collect(),
        ),
        other => other.clone(),
    }
}

/// 清理会话或目录名，防止路径穿越。
pub fn sanitize_id(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        .take(64)
        .collect();
    if cleaned.is_empty() {
        "session".to_string()
    } else {
        cleaned
    }
}

fn write_capped(
    out_dir: &Path,
    name: &str,
    body: &str,
    max_single: u64,
    rem_files: &mut usize,
    rem_bytes: &mut u64,
) -> Result<bool, String> {
    if *rem_files == 0 || body.is_empty() {
        return Ok(false);
    }
    let max_b = max_single.min(*rem_bytes) as usize;
    let slice = if body.len() <= max_b {
        body
    } else {
        let mut end = max_b;
        while end > 0 && !body.is_char_boundary(end) {
            end -= 1;
        }
        body[..end]
            .rfind('\n')
            .map_or(&body[..end], |nl| &body[..=nl])
    };
    if slice.is_empty() {
        return Ok(false);
    }
    fs::write(out_dir.join(name), slice).map_err(|e| format!("写入 {name} 失败：{e}"))?;
    *rem_files -= 1;
    *rem_bytes = rem_bytes.saturating_sub(slice.len() as u64);
    Ok(true)
}

/// 将脱敏证据包写入 `out_dir` 并返回 `EvidenceManifest`。
pub fn write_bundle(out_dir: &Path, input: &BundleInput<'_>) -> Result<EvidenceManifest, String> {
    fs::create_dir_all(out_dir).map_err(|e| format!("创建证据目录失败：{e}"))?;
    let max_single = input
        .limits
        .max_single_file_bytes
        .min(input.limits.max_total_bytes);
    let (mut rem_files, mut rem_bytes) = (
        input.limits.max_files.max(1).saturating_sub(1),
        input.limits.max_total_bytes,
    );
    let (mut oracle_files, mut log_files, mut screenshots) = (Vec::new(), Vec::new(), Vec::new());
    let mut replay_file = None;

    let oracle_body: String = input
        .events
        .iter()
        .filter_map(|ev| {
            let clean = OracleEvent {
                summary: redact_text(&ev.summary, input.extra_tokens),
                detail: ev
                    .detail
                    .as_ref()
                    .map(|d| redact_json(d, input.extra_tokens)),
                ..ev.clone()
            };
            serde_json::to_string(&clean).ok().map(|s| format!("{s}\n"))
        })
        .collect();
    if write_capped(
        out_dir,
        "oracle.jsonl",
        &oracle_body,
        max_single,
        &mut rem_files,
        &mut rem_bytes,
    )? {
        oracle_files.push("oracle.jsonl".to_string());
    }
    let total_frames = input.replay.map_or(0, |r| r.len() as u64);
    if let Some(replay) = input.replay.filter(|r| !r.is_empty()) {
        let body = replay.to_jsonl_with(|v| redact_json(v, input.extra_tokens));
        if write_capped(
            out_dir,
            "replay.jsonl",
            &body,
            max_single,
            &mut rem_files,
            &mut rem_bytes,
        )? {
            replay_file = Some("replay.jsonl".to_string());
        }
    }
    let logs_body: String = input
        .logs
        .iter()
        .map(|l| format!("{}\n", redact_text(l, input.extra_tokens)))
        .collect();
    if write_capped(
        out_dir,
        "logs.txt",
        &logs_body,
        max_single,
        &mut rem_files,
        &mut rem_bytes,
    )? {
        log_files.push("logs.txt".to_string());
    }
    if let Some(ring) = input.shot_ring.filter(|_| rem_files > 0 && rem_bytes > 0) {
        let written = ring
            .dump_to_dir(
                &out_dir.join("frames"),
                rem_files,
                rem_bytes.min(usize::MAX as u64) as usize,
            )
            .map_err(|e| format!("导出截图突发环失败：{e}"))?;
        screenshots.extend(written.into_iter().map(|n| format!("frames/{n}")));
    }
    let manifest = EvidenceManifest {
        schema_version: 1,
        session_id: sanitize_id(input.session_id),
        mission_id: sanitize_id(input.mission_id),
        profile: input.profile,
        clock_mode: input.clock_mode,
        replay_file,
        screenshots,
        oracle_events: oracle_files,
        logs: log_files,
        sanitized: true,
        total_frames,
        total_anomalies: input.events.len() as u64,
    };
    let bytes = serde_json::to_vec_pretty(&manifest).map_err(|e| format!("编码清单失败：{e}"))?;
    fs::write(out_dir.join("manifest.json"), bytes)
        .map_err(|e| format!("写入 manifest.json 失败：{e}"))?;
    Ok(manifest)
}
