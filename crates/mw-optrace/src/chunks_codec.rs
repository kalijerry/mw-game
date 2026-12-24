//! `.mwchunks` 二进制编解码：紧凑、无额外依赖、所有长度与下标均做边界检查。

use crate::chunks::{ChunkCapture, ChunkRecord, ChunkStage, ChunkTraffic};
use crate::DecodeError;

/// 文件魔数。
const MAGIC: &[u8; 4] = b"MWCK";
/// 当前格式版本。
pub const VERSION: u16 = 1;
/// 单份文件允许的最大区块记录数。
pub const MAX_RECORDS: usize = 16_384;
/// 单条原因字符串最大字节数（超出截断到 UTF-8 字符边界）。
pub const MAX_REASON_BYTES: usize = 256;

fn truncate_utf8(s: &str, max_bytes: usize) -> &str {
    if s.len() <= max_bytes {
        return s;
    }
    let mut end = max_bytes;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

/// 编码一份 [`ChunkCapture`] 为 `.mwchunks` 字节流。
pub fn encode(capture: &ChunkCapture) -> Vec<u8> {
    let mut out = Vec::with_capacity(128 + capture.chunks.len() * 64);
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&VERSION.to_le_bytes());
    for v in capture.center {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&capture.radius_h.to_le_bytes());
    out.extend_from_slice(&capture.radius_v.to_le_bytes());
    out.extend_from_slice(&capture.layer_y.to_le_bytes());
    out.extend_from_slice(&capture.start_unix_ms.to_le_bytes());
    out.extend_from_slice(&capture.span_us.to_le_bytes());
    let t = &capture.traffic;
    for v in [
        t.asked,
        t.received,
        t.unreadable,
        t.rejected,
        t.busy,
        t.failed,
        t.queued,
        t.flying,
        t.cooling,
        t.bytes_received,
        t.slowest_us,
    ] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    let count = capture.chunks.len().min(MAX_RECORDS);
    out.extend_from_slice(&(count as u32).to_le_bytes());
    for c in capture.chunks.iter().take(count) {
        for v in c.pos {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.push(c.stage as u8);
        let mut mask = 0u16;
        for (i, step) in c.steps_us.iter().enumerate() {
            if step.is_some() {
                mask |= 1u16 << i;
            }
        }
        out.extend_from_slice(&mask.to_le_bytes());
        out.extend_from_slice(&c.stuck_us.to_le_bytes());
        out.extend_from_slice(&c.total_us.to_le_bytes());
        for step in c.steps_us.iter().flatten() {
            out.extend_from_slice(&step.to_le_bytes());
        }
        let reason = truncate_utf8(&c.reason, MAX_REASON_BYTES);
        out.extend_from_slice(&(reason.len() as u16).to_le_bytes());
        out.extend_from_slice(reason.as_bytes());
    }
    out
}

struct Cursor<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Cursor<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], DecodeError> {
        let end = self.at.checked_add(n).ok_or(DecodeError::Truncated)?;
        let slice = self.bytes.get(self.at..end).ok_or(DecodeError::Truncated)?;
        self.at = end;
        Ok(slice)
    }
    fn u8(&mut self) -> Result<u8, DecodeError> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16, DecodeError> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }
    fn u32(&mut self) -> Result<u32, DecodeError> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn u64(&mut self) -> Result<u64, DecodeError> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
    fn i64(&mut self) -> Result<i64, DecodeError> {
        Ok(i64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
}

/// 解码 `.mwchunks` 字节流；坏文件返回 [`DecodeError`]，不会崩溃。
pub fn decode(bytes: &[u8]) -> Result<ChunkCapture, DecodeError> {
    let mut cur = Cursor { bytes, at: 0 };
    if cur.take(4)? != MAGIC {
        return Err(DecodeError::Magic);
    }
    let version = cur.u16()?;
    if version != VERSION {
        return Err(DecodeError::Version(version));
    }
    let center = [cur.i64()?, cur.i64()?, cur.i64()?];
    let radius_h = cur.u32()?;
    let radius_v = cur.u32()?;
    let layer_y = cur.i64()?;
    let start_unix_ms = cur.u64()?;
    let span_us = cur.u64()?;
    let traffic = ChunkTraffic {
        asked: cur.u64()?,
        received: cur.u64()?,
        unreadable: cur.u64()?,
        rejected: cur.u64()?,
        busy: cur.u64()?,
        failed: cur.u64()?,
        queued: cur.u64()?,
        flying: cur.u64()?,
        cooling: cur.u64()?,
        bytes_received: cur.u64()?,
        slowest_us: cur.u64()?,
    };
    let count = cur.u32()? as usize;
    if count > MAX_RECORDS {
        return Err(DecodeError::Truncated);
    }
    let mut chunks = Vec::with_capacity(count.min(256));
    for _ in 0..count {
        let pos = [cur.i64()?, cur.i64()?, cur.i64()?];
        let stage = ChunkStage::from_u8(cur.u8()?).ok_or(DecodeError::Truncated)?;
        let mask = cur.u16()?;
        if mask & !((1u16 << 11) - 1) != 0 {
            return Err(DecodeError::Truncated);
        }
        let stuck_us = cur.u64()?;
        let total_us = cur.u64()?;
        let mut steps_us = [None; 11];
        for (i, slot) in steps_us.iter_mut().enumerate() {
            if mask & (1u16 << i) != 0 {
                *slot = Some(cur.u64()?);
            }
        }
        let reason_len = cur.u16()? as usize;
        if reason_len > MAX_REASON_BYTES {
            return Err(DecodeError::Truncated);
        }
        let raw_reason = cur.take(reason_len)?;
        let reason = std::str::from_utf8(raw_reason)
            .map_err(|_| DecodeError::Truncated)?
            .to_owned();
        chunks.push(ChunkRecord {
            pos,
            stage,
            stuck_us,
            total_us,
            steps_us,
            reason,
        });
    }
    Ok(ChunkCapture {
        center,
        radius_h,
        radius_v,
        layer_y,
        start_unix_ms,
        span_us,
        traffic,
        chunks,
    })
}
