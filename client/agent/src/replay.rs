//! 确定性 JSONL 旁路回放录制器：按固定步长 `DT = 0.05s`（50ms）写出 `mw_playtest::ReplayFrame`。
//!
//! 帧序号、模拟拍号与 `elapsed_ms` 均只依赖模拟推进，不读取墙钟时间，确保相同输入多次运行
//! 产生完全一致的 JSONL 内容与摘要。

use crate::session::Session;
pub use mw_playtest::ReplayFrame;
use serde_json::{Map, Value};
use std::fs::{File, OpenOptions};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

impl Session {
    /// 返回当前回放录制器的 16 位十六进制摘要；未开启回放时返回 `None`。
    pub fn replay_digest(&self) -> Option<String> {
        self.replay.as_ref().map(ReplayRecorder::digest_hex)
    }
}

/// 与 [`crate::session::DT`] 对应的固定步长毫秒数（50 ms）。
pub const DT_MS: u64 = 50;

/// 需要脱敏处理的请求字段名（大小写不敏感，递归覆盖嵌套对象，避免泄露本机路径或令牌）。
const REDACTED_KEYS: [&str; 9] = [
    "dir",
    "world",
    "token",
    "auth_token",
    "probe_token",
    "api_key",
    "password",
    "secret",
    "authorization",
];

/// 字符串值中需要脱敏的本机路径前缀。
const PATH_PREFIXES: [&str; 4] = ["/Users/", "/home/", "/private/var/", "/var/folders/"];

const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

/// 根据模拟毫秒数换算固定 `DT = 0.05s` 模拟拍号。
pub const fn sim_tick_from_ms(elapsed_ms: u64) -> u64 {
    elapsed_ms / DT_MS
}

/// 剥离包装字段 `cmd` 并递归对敏感字段与字符串中的本机路径做脱敏处理。
pub fn sanitize_args(req: &Value) -> Option<Value> {
    let obj = req.as_object()?;
    let mut clean = Map::new();
    for (k, v) in obj {
        if k == "cmd" {
            continue;
        }
        if is_redacted_key(k) {
            clean.insert(k.clone(), Value::String("<redacted>".to_owned()));
        } else {
            clean.insert(k.clone(), sanitize_value(v));
        }
    }
    if clean.is_empty() {
        None
    } else {
        Some(Value::Object(clean))
    }
}

fn is_redacted_key(key: &str) -> bool {
    let lower = key.to_ascii_lowercase();
    REDACTED_KEYS.iter().any(|&k| k == lower)
}

fn sanitize_value(v: &Value) -> Value {
    match v {
        Value::Object(map) => {
            let mut clean = Map::new();
            for (k, val) in map {
                if is_redacted_key(k) {
                    clean.insert(k.clone(), Value::String("<redacted>".to_owned()));
                } else {
                    clean.insert(k.clone(), sanitize_value(val));
                }
            }
            Value::Object(clean)
        }
        Value::Array(items) => Value::Array(items.iter().map(sanitize_value).collect()),
        Value::String(s) => Value::String(redact_path_in_str(s)),
        other => other.clone(),
    }
}

fn redact_path_in_str(s: &str) -> String {
    let mut out = s.to_owned();
    for prefix in PATH_PREFIXES {
        while let Some(idx) = out.find(prefix) {
            let tail = &out[idx..];
            let end = tail
                .find(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | '"' | '\'' | ')'))
                .map_or(out.len(), |rel| idx + rel);
            out.replace_range(idx..end, "<path>");
        }
    }
    out
}

/// 对 JSONL 文本计算稳定的 64 位 FNV-1a 摘要，用于快速核对两次回放是否一致。
pub fn digest_jsonl(content: &str) -> u64 {
    fnv1a_update(FNV_OFFSET, content.as_bytes())
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

/// 旁路回放录制器，可落盘到 JSONL 文件或仅在内存中统计摘要。
pub struct ReplayRecorder {
    path: Option<PathBuf>,
    writer: Option<BufWriter<File>>,
    next_seq: u64,
    digest: u64,
}

impl ReplayRecorder {
    /// 打开或新建 JSONL 回放输出文件（父目录不存在时自动创建）。
    pub fn open(path: impl Into<PathBuf>) -> Result<Self, String> {
        let path = path.into();
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("无法创建回放目录 {}：{e}", parent.display()))?;
        }
        let file = OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .open(&path)
            .map_err(|e| format!("无法打开回放文件 {}：{e}", path.display()))?;
        Ok(Self {
            path: Some(path),
            writer: Some(BufWriter::new(file)),
            next_seq: 0,
            digest: FNV_OFFSET,
        })
    }

    /// 若提供路径则打开回放文件，否则返回 `Ok(None)`。
    pub fn open_opt(path: Option<&Path>) -> Result<Option<Self>, String> {
        path.map(Self::open).transpose()
    }

    /// 创建仅更新摘要、不写磁盘文件的内存录制器。
    pub fn in_memory() -> Self {
        Self {
            path: None,
            writer: None,
            next_seq: 0,
            digest: FNV_OFFSET,
        }
    }

    /// 追加一帧确定性回放记录，并立即刷新缓冲以避免异常退出丢帧。
    pub fn record(
        &mut self,
        elapsed_ms: u64,
        action: &str,
        raw_req: &Value,
    ) -> Result<ReplayFrame, String> {
        self.next_seq += 1;
        let frame = ReplayFrame {
            seq: self.next_seq,
            sim_tick: sim_tick_from_ms(elapsed_ms),
            frame_index: self.next_seq,
            elapsed_ms,
            action: action.to_owned(),
            args: sanitize_args(raw_req),
            screenshot_ref: None,
            anomaly_seqs: Vec::new(),
        };
        let mut line =
            serde_json::to_string(&frame).map_err(|e| format!("序列化回放帧失败：{e}"))?;
        line.push('\n');
        self.digest = fnv1a_update(self.digest, line.as_bytes());
        if let Some(w) = &mut self.writer {
            w.write_all(line.as_bytes())
                .map_err(|e| format!("写入回放文件失败：{e}"))?;
            w.flush().map_err(|e| format!("刷新回放文件失败：{e}"))?;
        }
        Ok(frame)
    }

    /// 已录制的帧数。
    pub const fn frames(&self) -> u64 {
        self.next_seq
    }

    /// 当前已录制 JSONL 内容的 64 位 FNV-1a 摘要。
    pub const fn digest(&self) -> u64 {
        self.digest
    }

    /// 返回固定 16 位小写十六进制摘要。
    pub fn digest_hex(&self) -> String {
        format!("{:016x}", self.digest)
    }

    /// 返回输出文件路径（内存录制器为 `None`）。
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::DT;
    use serde_json::json;

    #[test]
    fn dt_ms_matches_session_dt() {
        assert_eq!((f64::from(DT) * 1000.0).round() as u64, DT_MS);
        assert_eq!(sim_tick_from_ms(0), 0);
        assert_eq!(sim_tick_from_ms(100), 2);
        assert_eq!(sim_tick_from_ms(149), 2);
        assert_eq!(sim_tick_from_ms(150), 3);
    }

    #[test]
    fn recorder_produces_identical_digest_and_redacts_paths() {
        let mut r1 = ReplayRecorder::in_memory();
        let mut r2 = ReplayRecorder::in_memory();
        let reqs = [
            (0, "agent.state", json!({"cmd": "agent.state"})),
            (
                500,
                "agent.act",
                json!({"cmd": "agent.act", "forward": true, "seconds": 0.5}),
            ),
            (
                500,
                "agent.world",
                json!({"cmd": "agent.world", "dir": "/Users/secret/world", "seed": 7}),
            ),
        ];
        for (ms, cmd, req) in &reqs {
            let f1 = r1.record(*ms, cmd, req).unwrap();
            let f2 = r2.record(*ms, cmd, req).unwrap();
            assert_eq!(f1, f2);
        }
        assert_eq!(r1.frames(), 3);
        assert_eq!(r1.digest(), r2.digest());
        assert_eq!(r1.digest_hex(), r2.digest_hex());
        let clean = sanitize_args(&reqs[2].2).unwrap();
        assert_eq!(clean["dir"], "<redacted>");
        assert!(clean.get("cmd").is_none());
        assert_eq!(clean["seed"], 7);

        let nested = json!({
            "cmd": "agent.test",
            "probe_token": "abc",
            "api_key": "k",
            "password": "p",
            "meta": {"secret": "s", "note": "open /Users/alice/saves/w1 now"}
        });
        let cn = sanitize_args(&nested).unwrap();
        assert_eq!(cn["probe_token"], "<redacted>");
        assert_eq!(cn["api_key"], "<redacted>");
        assert_eq!(cn["password"], "<redacted>");
        assert_eq!(cn["meta"]["secret"], "<redacted>");
        assert_eq!(cn["meta"]["note"], "open <path> now");
    }
}
