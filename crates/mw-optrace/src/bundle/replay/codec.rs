//! `MWREPLAY` 二进制编码：全部小端、严格有界、拒绝非法路径/非单调时间/非有限浮点。
//!
//! 头部 24 字节：`MWREPLAY`（8 字节）、版本 `u16 = 1`、保留标志 `u16 = 0`、
//! 保留 `u32 = 0`、文件总长度 `u64`（必须等于输入长度）。

use super::{
    validate_rel_path, PresenceStep, ReplayBundle, MAX_REPLAY_CHUNKS, MAX_REPLAY_CMD_BYTES,
    MAX_REPLAY_DOMAINS, MAX_REPLAY_DOMAIN_BYTES, MAX_REPLAY_DOMAIN_NAME, MAX_REPLAY_FILES,
    MAX_REPLAY_FILE_BYTES, MAX_REPLAY_PACKS, MAX_REPLAY_PACK_LEN, MAX_REPLAY_PATH_LEN,
    MAX_REPLAY_STEPS, MAX_REPLAY_TOTAL_BYTES, MAX_TICK_MS,
};
use crate::encode_server;
use std::collections::BTreeSet;
use std::fmt;

pub(super) const MAGIC: &[u8; 8] = b"MWREPLAY";
/// 当前重放包格式版本。
pub const VERSION: u16 = 1;
pub(super) const HEADER_BYTES: usize = 24;

/// 重放包编码或解码失败原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReplayError {
    /// 不是 `MWREPLAY` 重放载荷。
    Magic,
    /// 不支持的版本号。
    Version(u16),
    /// 截断、尾部字节、非法 UTF-8、路径穿越、非单调时间、非法浮点或重复项。
    Corrupt(&'static str),
    /// 超过安全大小或数量上限。
    TooLarge,
}

impl fmt::Display for ReplayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Magic => f.write_str("不是现场重放包"),
            Self::Version(v) => write!(f, "不支持的重放包版本 {v}（当前支持 {VERSION}）"),
            Self::Corrupt(msg) => write!(f, "重放包无效：{msg}"),
            Self::TooLarge => f.write_str("重放包超出安全上限"),
        }
    }
}

impl std::error::Error for ReplayError {}

fn put_str(out: &mut Vec<u8>, s: &str, max: usize) -> Result<(), ReplayError> {
    if s.len() > max {
        return Err(ReplayError::TooLarge);
    }
    let len = u16::try_from(s.len()).map_err(|_| ReplayError::TooLarge)?;
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(s.as_bytes());
    Ok(())
}

fn put_vec3_i64(out: &mut Vec<u8>, v: [i64; 3]) {
    for c in v {
        out.extend_from_slice(&c.to_le_bytes());
    }
}

pub(super) fn check_presence(p: &PresenceStep) -> Result<(), ReplayError> {
    if p.feet.iter().any(|v| !v.is_finite()) || !p.yaw.is_finite() || !p.pitch.is_finite() {
        return Err(ReplayError::Corrupt("non-finite presence value"));
    }
    Ok(())
}

/// 编码 [`ReplayBundle`] 为 `MWREPLAY` 字节流。
pub fn encode(bundle: &ReplayBundle) -> Result<Vec<u8>, ReplayError> {
    if bundle.tick_ms == 0 || bundle.tick_ms > MAX_TICK_MS {
        return Err(ReplayError::Corrupt("invalid tick_ms"));
    }
    if bundle.packs.len() > MAX_REPLAY_PACKS
        || bundle.chunks.len() > MAX_REPLAY_CHUNKS
        || bundle.files.len() > MAX_REPLAY_FILES
        || bundle.steps.len() > MAX_REPLAY_STEPS
    {
        return Err(ReplayError::TooLarge);
    }
    let mut out = Vec::with_capacity(256);
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&VERSION.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u64.to_le_bytes());

    out.extend_from_slice(&bundle.tick_ms.to_le_bytes());
    out.extend_from_slice(&bundle.player_id.to_le_bytes());
    put_vec3_i64(&mut out, bundle.spawn);

    out.extend_from_slice(&(bundle.packs.len() as u16).to_le_bytes());
    for pack in &bundle.packs {
        put_str(&mut out, pack, MAX_REPLAY_PACK_LEN)?;
    }

    out.extend_from_slice(&(bundle.chunks.len() as u32).to_le_bytes());
    for &c in &bundle.chunks {
        put_vec3_i64(&mut out, c);
    }

    out.extend_from_slice(&(bundle.files.len() as u32).to_le_bytes());
    let mut seen_paths = BTreeSet::new();
    let mut total_bytes = 0usize;
    for f in &bundle.files {
        validate_rel_path(&f.path)?;
        if !seen_paths.insert(f.path.as_str()) {
            return Err(ReplayError::Corrupt("duplicate slice path"));
        }
        if f.bytes.len() > MAX_REPLAY_FILE_BYTES {
            return Err(ReplayError::TooLarge);
        }
        total_bytes = total_bytes
            .checked_add(f.bytes.len())
            .ok_or(ReplayError::TooLarge)?;
        if total_bytes > MAX_REPLAY_TOTAL_BYTES {
            return Err(ReplayError::TooLarge);
        }
        put_str(&mut out, &f.path, MAX_REPLAY_PATH_LEN)?;
        out.extend_from_slice(&(f.bytes.len() as u32).to_le_bytes());
        out.extend_from_slice(&f.bytes);
    }

    out.extend_from_slice(&(bundle.steps.len() as u32).to_le_bytes());
    let mut prev_ms = 0u64;
    for (idx, step) in bundle.steps.iter().enumerate() {
        if idx > 0 && step.game_ms < prev_ms {
            return Err(ReplayError::Corrupt("non-monotonic game_ms"));
        }
        prev_ms = step.game_ms;
        if step.op == 0 {
            return Err(ReplayError::Corrupt("zero op id"));
        }
        if step.cmd_bytes.is_empty() || step.cmd_bytes.len() > MAX_REPLAY_CMD_BYTES {
            return Err(ReplayError::Corrupt("invalid cmd_bytes length"));
        }
        let flags = u8::from(step.presence.is_some()) | (u8::from(step.expected.is_some()) << 1);
        out.extend_from_slice(&step.game_ms.to_le_bytes());
        out.extend_from_slice(&step.op.to_le_bytes());
        out.push(flags);
        out.extend_from_slice(&(step.cmd_bytes.len() as u16).to_le_bytes());
        out.extend_from_slice(&step.cmd_bytes);
        if let Some(p) = &step.presence {
            check_presence(p)?;
            for v in p.feet {
                out.extend_from_slice(&v.to_le_bytes());
            }
            out.extend_from_slice(&p.yaw.to_le_bytes());
            out.extend_from_slice(&p.pitch.to_le_bytes());
        }
        if let Some(exp) = &step.expected {
            if exp.domains.len() > MAX_REPLAY_DOMAINS {
                return Err(ReplayError::TooLarge);
            }
            out.extend_from_slice(&encode_server(std::slice::from_ref(&exp.server)));
            out.extend_from_slice(&(exp.domains.len() as u16).to_le_bytes());
            for (name, bytes) in &exp.domains {
                if bytes.len() > MAX_REPLAY_DOMAIN_BYTES {
                    return Err(ReplayError::TooLarge);
                }
                put_str(&mut out, name, MAX_REPLAY_DOMAIN_NAME)?;
                out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
                out.extend_from_slice(bytes);
            }
        }
    }

    let total = out.len() as u64;
    out[16..24].copy_from_slice(&total.to_le_bytes());
    Ok(out)
}
