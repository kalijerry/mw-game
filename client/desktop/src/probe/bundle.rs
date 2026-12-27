//! 桌面端现场快照打包：常驻保留最近 60 秒按键输入与收发消息头，一键打包 `.mwbundle`。
//!
//! - 默认脱敏：复用 `mw-optrace::text::Redactor` 与 `bundle::sanitize_text`，剔除账号、地址、
//!   用户目录、令牌、票据、世界种子和聊天内容。
//! - 存档切片与内存转储默认关闭；仅在探针命令显式传 `include_save` / `include_mem` 时附带。
//! - 绝不自动上传。

use mw_net::optrace::bundle::{
    self, encode, sanitize_text, BundleMeta, InputNetRings, LogSample, MsgDir, SnapshotBundle,
    MAX_LOGS, WINDOW_US,
};
use mw_net::optrace::chunks as op_chunks;
use mw_net::optrace::text::Redactor;
use mw_telemetry::control::Extension;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

/// 现场打包探针命令前缀。
pub const CMD_PREFIX_BUNDLE: &str = "bundle.";

static RINGS: OnceLock<InputNetRings> = OnceLock::new();
static PLAYERS: OnceLock<Mutex<Vec<String>>> = OnceLock::new();
static SAVE_SEQ: AtomicU64 = AtomicU64::new(1);

fn rings() -> &'static InputNetRings {
    RINGS.get_or_init(InputNetRings::default)
}

/// 登记当前会话里出现过的玩家名，打包时交给 `Redactor` 脱敏为 `p1`/`p2`。
pub(crate) fn note_players(names: &[String]) {
    if super::get().is_none() {
        return;
    }
    let store = PLAYERS.get_or_init(Mutex::default);
    if let Ok(mut list) = store.lock() {
        for name in names {
            if !name.is_empty() && !list.iter().any(|p| p == name) {
                if list.len() >= 128 {
                    list.remove(0);
                }
                list.push(name.clone());
            }
        }
    }
}

fn known_players() -> Vec<String> {
    PLAYERS
        .get()
        .and_then(|m| m.lock().ok())
        .map_or_else(Vec::new, |l| l.clone())
}

fn clean(redactor: &Redactor, text: &str) -> String {
    let first = mw_telemetry::crash::redact_user_paths(text);
    sanitize_text(redactor, &first)
}

fn now_us() -> u64 {
    super::get().map_or(0, |d| d.hub.uptime_ms().saturating_mul(1000))
}

/// 记录一次物理按键事件（不含输入文本字符）。未开启探针时仅做一次原子读。
pub(crate) fn record_key(key: &str, down: bool, repeat: bool) {
    if super::get().is_none() {
        return;
    }
    rings().push_key(now_us(), key, down, repeat);
}

/// 记录一次收发消息头（不含消息体、聊天内容或地址）。未开启探针时仅做一次原子读。
pub(crate) fn record_msg_header(dir: MsgDir, kind: &str, bytes: u32, ok: bool) {
    if super::get().is_none() {
        return;
    }
    rings().push_msg(now_us(), dir, kind, bytes, ok);
}

fn safe_settings() -> Vec<(String, String)> {
    let s = crate::storage::load_settings().0;
    vec![
        ("locale", s.locale),
        ("render_distance", s.render_distance.to_string()),
        ("detail_distance", s.detail_distance.to_string()),
        ("simulation_distance", s.simulation_distance.to_string()),
        ("fov", format!("{:.1}", s.fov)),
        ("gui_scale", format!("{:.2}", s.gui_scale)),
        ("master_volume", format!("{:.2}", s.master_volume)),
        ("vsync", s.vsync.to_string()),
        ("shaders", format!("{:?}", s.shaders)),
        ("block_pack", format!("{:?}", s.block_pack)),
        ("texture_size", s.texture_size.to_string()),
        ("bushy_leaves", s.bushy_leaves.to_string()),
        ("dev_tools", s.dev_tools.to_string()),
    ]
    .into_iter()
    .map(|(k, v)| (k.into(), v))
    .collect()
}

fn capture_trace_redacted(redactor: &Redactor) -> Vec<u8> {
    if !mw_telemetry::trace::recording() {
        return Vec::new();
    }
    let mut cap = mw_telemetry::trace::capture();
    cap.meta.retain(|(k, _)| !bundle::is_sensitive_key(k));
    for (k, v) in &mut cap.meta {
        *k = clean(redactor, k);
        *v = clean(redactor, v);
    }
    for s in &mut cap.sites {
        s.name = clean(redactor, &s.name);
        s.file = clean(redactor, &s.file);
    }
    for t in &mut cap.threads {
        t.name = clean(redactor, &t.name);
    }
    cap.encode()
}

fn capture_ops_recent() -> Vec<u8> {
    let Some(log) = super::text::ops_log() else {
        return Vec::new();
    };
    let mut events = log.events();
    if events.is_empty() {
        return Vec::new();
    }
    if let Some(last) = events.iter().map(|e| e.t_us).max() {
        let cutoff = last.saturating_sub(WINDOW_US);
        events.retain(|e| e.t_us >= cutoff);
    }
    mw_net::optrace::encode_with_server(log.start_unix_ms(), &events, &log.server_records())
}

fn capture_chunks_redacted(redactor: &Redactor) -> Vec<u8> {
    let Some(net_chunks) = super::text::chunk_diag() else {
        return Vec::new();
    };
    let mut cap = net_chunks.snapshot_current();
    if cap.chunks.is_empty() && cap.traffic == op_chunks::ChunkTraffic::default() {
        return Vec::new();
    }
    for c in &mut cap.chunks {
        if !c.reason.is_empty() {
            c.reason = clean(redactor, &c.reason);
        }
    }
    op_chunks::encode(&cap)
}

/// 构建最近 60 秒的脱敏现场快照包。`include_save` 与 `include_mem` 默认关闭。
pub(crate) fn build_bundle(include_save: bool, include_mem: bool) -> SnapshotBundle {
    let redactor = Redactor::local(known_players());
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64);
    let now = now_us();
    let (keys, messages, cutoff_us) = rings().snapshot(now);

    let (meta, logs) = if let Some(d) = super::get() {
        let sys = d.hub.system();
        let extra = |key: &str| {
            sys.extra
                .iter()
                .find(|(k, _)| k == key)
                .map_or("", |(_, v)| v.as_str())
        };
        let cutoff_ms = cutoff_us / 1000;
        let logs: Vec<LogSample> = d
            .hub
            .recent_logs(MAX_LOGS)
            .into_iter()
            .filter(|e| e.t_ms >= cutoff_ms)
            .map(|e| LogSample {
                t_us: e.t_ms.saturating_sub(cutoff_ms).saturating_mul(1000),
                level: e.level.name().to_owned(),
                target: e.target,
                message: e.message,
            })
            .collect();
        let span_us = now.saturating_sub(cutoff_us);
        let meta = BundleMeta {
            build: extra("version").to_owned(),
            os: sys.os,
            arch: sys.arch,
            gpu: sys.gpu.map_or_else(String::new, |g| g.name),
            remote: extra("mode") == "remote",
            start_unix_ms: now_ms.saturating_sub(span_us / 1000),
            span_us,
        };
        (meta, logs)
    } else {
        (
            BundleMeta {
                build: crate::build_tag(),
                os: std::env::consts::OS.to_owned(),
                arch: std::env::consts::ARCH.to_owned(),
                start_unix_ms: now_ms,
                ..BundleMeta::default()
            },
            Vec::new(),
        )
    };

    let save_slice = include_save.then(|| {
        json!({"kind": "save_slice_meta", "note": "仅含脱敏元数据标记，不含世界种子与存档明文"})
            .to_string()
            .into_bytes()
    });
    let mem_dump = include_mem.then(|| {
        let rss = mw_telemetry::process_memory();
        json!({"kind": "mem_summary", "process_bytes": rss, "note": "仅含进程内存统计摘要"})
            .to_string()
            .into_bytes()
    });

    let mut snap = SnapshotBundle {
        meta,
        settings: safe_settings(),
        keys,
        messages,
        logs,
        ops_bytes: capture_ops_recent(),
        trace_bytes: capture_trace_redacted(&redactor),
        chunks_bytes: capture_chunks_redacted(&redactor),
        save_slice,
        mem_dump,
        redacted: false,
    };
    snap.redact(&redactor);
    for l in &mut snap.logs {
        l.target = mw_telemetry::crash::redact_user_paths(&l.target);
        l.message = mw_telemetry::crash::redact_user_paths(&l.message);
    }
    snap
}

/// 原子落盘一份 `.mwbundle` 到探针录制目录，返回路径。
pub(crate) fn save_bundle(include_save: bool, include_mem: bool) -> Result<PathBuf, String> {
    let dir = mw_telemetry::probe::trace_dir();
    save_bundle_to(&dir, include_save, include_mem)
}

fn save_bundle_to(dir: &Path, include_save: bool, include_mem: bool) -> Result<PathBuf, String> {
    let snap = build_bundle(include_save, include_mem);
    let bytes = encode(&snap);
    std::fs::create_dir_all(dir).map_err(|e| format!("建不了目录：{e}"))?;
    let stamp_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64);
    let pid = std::process::id();
    let seq = SAVE_SEQ.fetch_add(1, Ordering::Relaxed);
    let path = dir.join(format!("snapshot-{stamp_ms}-{pid}-{seq}.mwbundle"));
    let part = dir.join(format!("snapshot-{pid}-{seq}.part"));
    std::fs::write(&part, &bytes).map_err(|e| format!("写不了快照包：{e}"))?;
    std::fs::rename(&part, &path).map_err(|e| format!("落盘快照包失败：{e}"))?;
    Ok(path)
}

struct BundleExt;

impl Extension for BundleExt {
    fn tools(&self) -> Value {
        json!([{
            "name": "bundle.save",
            "title": "打包最近 60 秒现场",
            "description": "将最近 60 秒时间线、操作、按键、消息头、日志与设置打包为脱敏的 .mwbundle 文件。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "include_save": {"type": "boolean"},
                    "include_mem": {"type": "boolean"}
                }
            },
            "readOnly": false
        }])
    }

    fn handle(&self, req: &Value) -> Option<Value> {
        if req.get("cmd").and_then(Value::as_str)? != "bundle.save" {
            return None;
        }
        let flag = |k| req.get(k).and_then(Value::as_bool).unwrap_or(false);
        match save_bundle(flag("include_save"), flag("include_mem")) {
            Ok(path) => Some(json!({"ok": true, "path": path})),
            Err(e) => Some(json!({"ok": false, "error": e})),
        }
    }
}

/// 返回供探针挂载的 `bundle.*` 扩展实现。
pub fn extension() -> Arc<dyn Extension> {
    Arc::new(BundleExt)
}
