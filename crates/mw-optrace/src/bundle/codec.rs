//! `.mwbundle` 二进制编解码：全部小端、TLV 分节、严格有界校验。
//!
//! 头部 24 字节：`MWBUNDLE`（8 字节）、版本 `u16`、标志 `u16`（bit0 已脱敏，bit1 联机）、
//! 保留 `u32`、总长度 `u64`（必须等于文件字节数）。之后是若干 `[tag: u8][len: u32][payload]` 分节。

use super::{
    truncate_utf8, SnapshotBundle, MAX_ATTACHMENT_BYTES, MAX_KEYS, MAX_LOGS, MAX_MESSAGES,
    MAX_SECTION_BYTES, MAX_SETTINGS, MAX_SMALL_STR, MAX_TEXT_STR,
};
use std::fmt;

pub(super) const MAGIC: &[u8; 8] = b"MWBUNDLE";
/// 当前格式版本。
pub const VERSION: u16 = 1;
pub(super) const HEADER_BYTES: usize = 24;
pub(super) const FLAG_REDACTED: u16 = 1 << 0;
pub(super) const FLAG_REMOTE: u16 = 1 << 1;

pub(super) const TAG_META: u8 = 1;
pub(super) const TAG_SETTINGS: u8 = 2;
pub(super) const TAG_KEYS: u8 = 3;
pub(super) const TAG_MESSAGES: u8 = 4;
pub(super) const TAG_LOGS: u8 = 5;
pub(super) const TAG_OPS: u8 = 6;
pub(super) const TAG_TRACE: u8 = 7;
pub(super) const TAG_CHUNKS: u8 = 8;
pub(super) const TAG_SAVE_SLICE: u8 = 9;
pub(super) const TAG_MEM_DUMP: u8 = 10;

/// `.mwbundle` 解码失败原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BundleError {
    /// 不是现场快照包文件。
    Magic,
    /// 不支持的格式版本。
    Version(u16),
    /// 长度不符、截断、重复节或内容畸形。
    Corrupt(&'static str),
    /// 超出安全大小上限。
    TooLarge,
}

impl fmt::Display for BundleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Magic => f.write_str("不是现场快照包文件"),
            Self::Version(v) => write!(f, "不支持的快照包版本 {v}（当前支持 {VERSION}）"),
            Self::Corrupt(msg) => write!(f, "快照包已损坏：{msg}"),
            Self::TooLarge => f.write_str("快照包或其内嵌分节超出安全大小上限"),
        }
    }
}

impl std::error::Error for BundleError {}

fn put_str(out: &mut Vec<u8>, s: &str, max_bytes: usize) {
    let s = truncate_utf8(s, max_bytes);
    out.extend_from_slice(&(s.len() as u16).to_le_bytes());
    out.extend_from_slice(s.as_bytes());
}

fn push_section(out: &mut Vec<u8>, tag: u8, payload: &[u8]) {
    if payload.is_empty() {
        return;
    }
    out.push(tag);
    out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    out.extend_from_slice(payload);
}

/// 编码 [`SnapshotBundle`] 为 `.mwbundle` 字节流。
pub fn encode(bundle: &SnapshotBundle) -> Vec<u8> {
    let mut out = Vec::with_capacity(256 + bundle.ops_bytes.len() + bundle.trace_bytes.len());
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&VERSION.to_le_bytes());
    let flags = (u16::from(bundle.redacted) * FLAG_REDACTED)
        | (u16::from(bundle.meta.remote) * FLAG_REMOTE);
    out.extend_from_slice(&flags.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u64.to_le_bytes());

    let mut meta = Vec::new();
    put_str(&mut meta, &bundle.meta.build, MAX_SMALL_STR);
    put_str(&mut meta, &bundle.meta.os, MAX_SMALL_STR);
    put_str(&mut meta, &bundle.meta.arch, MAX_SMALL_STR);
    put_str(&mut meta, &bundle.meta.gpu, MAX_SMALL_STR);
    meta.extend_from_slice(&bundle.meta.start_unix_ms.to_le_bytes());
    meta.extend_from_slice(&bundle.meta.span_us.to_le_bytes());
    push_section(&mut out, TAG_META, &meta);

    if !bundle.settings.is_empty() {
        let mut buf = Vec::new();
        let n = bundle.settings.len().min(MAX_SETTINGS);
        buf.extend_from_slice(&(n as u32).to_le_bytes());
        for (k, v) in bundle.settings.iter().take(n) {
            put_str(&mut buf, k, MAX_SMALL_STR);
            put_str(&mut buf, v, MAX_TEXT_STR);
        }
        push_section(&mut out, TAG_SETTINGS, &buf);
    }

    if !bundle.keys.is_empty() {
        let mut buf = Vec::new();
        let n = bundle.keys.len().min(MAX_KEYS);
        buf.extend_from_slice(&(n as u32).to_le_bytes());
        for k in bundle.keys.iter().take(n) {
            buf.extend_from_slice(&k.t_us.to_le_bytes());
            buf.push(u8::from(k.down) | (u8::from(k.repeat) << 1));
            put_str(&mut buf, &k.key, MAX_SMALL_STR);
        }
        push_section(&mut out, TAG_KEYS, &buf);
    }

    if !bundle.messages.is_empty() {
        let mut buf = Vec::new();
        let n = bundle.messages.len().min(MAX_MESSAGES);
        buf.extend_from_slice(&(n as u32).to_le_bytes());
        for m in bundle.messages.iter().take(n) {
            buf.extend_from_slice(&m.t_us.to_le_bytes());
            buf.push(m.dir as u8);
            buf.push(u8::from(m.ok));
            buf.extend_from_slice(&m.bytes.to_le_bytes());
            put_str(&mut buf, &m.kind, MAX_SMALL_STR);
        }
        push_section(&mut out, TAG_MESSAGES, &buf);
    }

    if !bundle.logs.is_empty() {
        let mut buf = Vec::new();
        let n = bundle.logs.len().min(MAX_LOGS);
        buf.extend_from_slice(&(n as u32).to_le_bytes());
        for l in bundle.logs.iter().take(n) {
            buf.extend_from_slice(&l.t_us.to_le_bytes());
            put_str(&mut buf, &l.level, MAX_SMALL_STR);
            put_str(&mut buf, &l.target, MAX_SMALL_STR);
            put_str(&mut buf, &l.message, MAX_TEXT_STR);
        }
        push_section(&mut out, TAG_LOGS, &buf);
    }

    fn capped(bytes: &[u8], limit: usize) -> &[u8] {
        &bytes[..bytes.len().min(limit)]
    }
    push_section(
        &mut out,
        TAG_OPS,
        capped(&bundle.ops_bytes, MAX_SECTION_BYTES),
    );
    push_section(
        &mut out,
        TAG_TRACE,
        capped(&bundle.trace_bytes, MAX_SECTION_BYTES),
    );
    push_section(
        &mut out,
        TAG_CHUNKS,
        capped(&bundle.chunks_bytes, MAX_SECTION_BYTES),
    );
    if let Some(save) = &bundle.save_slice {
        push_section(&mut out, TAG_SAVE_SLICE, capped(save, MAX_ATTACHMENT_BYTES));
    }
    if let Some(mem) = &bundle.mem_dump {
        push_section(&mut out, TAG_MEM_DUMP, capped(mem, MAX_ATTACHMENT_BYTES));
    }

    let total = out.len() as u64;
    out[16..24].copy_from_slice(&total.to_le_bytes());
    out
}
