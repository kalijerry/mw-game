//! `.mwbundle` 严格有界解码器：拒绝截断、重复节、未知节、非法 UTF-8 与超大长度声明。

use super::codec::{
    BundleError, FLAG_REDACTED, FLAG_REMOTE, HEADER_BYTES, MAGIC, TAG_CHUNKS, TAG_KEYS, TAG_LOGS,
    TAG_MEM_DUMP, TAG_MESSAGES, TAG_META, TAG_OPS, TAG_SAVE_SLICE, TAG_SETTINGS, TAG_TRACE,
    VERSION,
};
use crate::bundle::{
    BundleMeta, KeySample, LogSample, MsgDir, MsgHeader, SnapshotBundle, MAX_ATTACHMENT_BYTES,
    MAX_KEYS, MAX_LOGS, MAX_MESSAGES, MAX_SECTION_BYTES, MAX_SETTINGS, MAX_SMALL_STR, MAX_TEXT_STR,
};

struct Cursor<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Cursor<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], BundleError> {
        let end = self
            .at
            .checked_add(n)
            .ok_or(BundleError::Corrupt("offset overflow"))?;
        let slice = self
            .bytes
            .get(self.at..end)
            .ok_or(BundleError::Corrupt("unexpected eof"))?;
        self.at = end;
        Ok(slice)
    }

    fn u8(&mut self) -> Result<u8, BundleError> {
        Ok(self.take(1)?[0])
    }

    fn u16(&mut self) -> Result<u16, BundleError> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }

    fn u32(&mut self) -> Result<u32, BundleError> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }

    fn u64(&mut self) -> Result<u64, BundleError> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }

    fn text(&mut self, max_bytes: usize) -> Result<String, BundleError> {
        let len = usize::from(self.u16()?);
        if len > max_bytes {
            return Err(BundleError::TooLarge);
        }
        let raw = self.take(len)?;
        std::str::from_utf8(raw)
            .map(str::to_owned)
            .map_err(|_| BundleError::Corrupt("invalid utf-8"))
    }

    fn count(&mut self, max_items: usize, min_bytes: usize) -> Result<usize, BundleError> {
        let n = self.u32()? as usize;
        if n > max_items {
            return Err(BundleError::TooLarge);
        }
        let rem = self.bytes.len().saturating_sub(self.at);
        if n > rem / min_bytes.max(1) {
            return Err(BundleError::Corrupt("count exceeds section length"));
        }
        Ok(n)
    }
}

/// 解码 `.mwbundle` 字节流；任何坏文件、截断、超限或畸形输入都返回 [`BundleError`]，不崩溃不 OOM。
pub fn decode(bytes: &[u8]) -> Result<SnapshotBundle, BundleError> {
    if bytes.len() < HEADER_BYTES || &bytes[..8] != MAGIC {
        return Err(BundleError::Magic);
    }
    let mut cur = Cursor { bytes, at: 8 };
    let version = cur.u16()?;
    if version != VERSION {
        return Err(BundleError::Version(version));
    }
    let flags = cur.u16()?;
    let _reserved = cur.u32()?;
    let declared_len = cur.u64()?;
    if declared_len != bytes.len() as u64 {
        return Err(BundleError::Corrupt("length mismatch"));
    }

    let mut bundle = SnapshotBundle {
        meta: BundleMeta {
            remote: flags & FLAG_REMOTE != 0,
            ..BundleMeta::default()
        },
        redacted: flags & FLAG_REDACTED != 0,
        ..SnapshotBundle::default()
    };
    let mut seen = 0u32;
    while cur.at < bytes.len() {
        let tag = cur.u8()?;
        let len = cur.u32()? as usize;
        let max_len = match tag {
            TAG_SAVE_SLICE | TAG_MEM_DUMP => MAX_ATTACHMENT_BYTES,
            _ => MAX_SECTION_BYTES,
        };
        if len > max_len {
            return Err(BundleError::TooLarge);
        }
        if tag < 32 {
            let bit = 1u32 << tag;
            if seen & bit != 0 {
                return Err(BundleError::Corrupt("duplicate section"));
            }
            seen |= bit;
        }
        let payload = cur.take(len)?;
        decode_section(&mut bundle, tag, payload)?;
    }
    Ok(bundle)
}

fn decode_section(bundle: &mut SnapshotBundle, tag: u8, payload: &[u8]) -> Result<(), BundleError> {
    let mut s = Cursor {
        bytes: payload,
        at: 0,
    };
    match tag {
        TAG_META => {
            bundle.meta.build = s.text(MAX_SMALL_STR)?;
            bundle.meta.os = s.text(MAX_SMALL_STR)?;
            bundle.meta.arch = s.text(MAX_SMALL_STR)?;
            bundle.meta.gpu = s.text(MAX_SMALL_STR)?;
            bundle.meta.start_unix_ms = s.u64()?;
            bundle.meta.span_us = s.u64()?;
            finish(&s)?;
        }
        TAG_SETTINGS => {
            let n = s.count(MAX_SETTINGS, 4)?;
            for _ in 0..n {
                bundle
                    .settings
                    .push((s.text(MAX_SMALL_STR)?, s.text(MAX_TEXT_STR)?));
            }
            finish(&s)?;
        }
        TAG_KEYS => {
            let n = s.count(MAX_KEYS, 11)?;
            for _ in 0..n {
                let t_us = s.u64()?;
                let b = s.u8()?;
                if b & !3 != 0 {
                    return Err(BundleError::Corrupt("invalid key flags"));
                }
                bundle.keys.push(KeySample {
                    t_us,
                    down: b & 1 != 0,
                    repeat: b & 2 != 0,
                    key: s.text(MAX_SMALL_STR)?,
                });
            }
            finish(&s)?;
        }
        TAG_MESSAGES => {
            let n = s.count(MAX_MESSAGES, 16)?;
            for _ in 0..n {
                let t_us = s.u64()?;
                let dir =
                    MsgDir::from_u8(s.u8()?).ok_or(BundleError::Corrupt("invalid msg dir"))?;
                let ok = match s.u8()? {
                    0 => false,
                    1 => true,
                    _ => return Err(BundleError::Corrupt("invalid msg ok flag")),
                };
                let bytes = s.u32()?;
                bundle.messages.push(MsgHeader {
                    t_us,
                    dir,
                    kind: s.text(MAX_SMALL_STR)?,
                    bytes,
                    ok,
                });
            }
            finish(&s)?;
        }
        TAG_LOGS => {
            let n = s.count(MAX_LOGS, 14)?;
            for _ in 0..n {
                bundle.logs.push(LogSample {
                    t_us: s.u64()?,
                    level: s.text(MAX_SMALL_STR)?,
                    target: s.text(MAX_SMALL_STR)?,
                    message: s.text(MAX_TEXT_STR)?,
                });
            }
            finish(&s)?;
        }
        TAG_OPS => bundle.ops_bytes = payload.to_vec(),
        TAG_TRACE => bundle.trace_bytes = payload.to_vec(),
        TAG_CHUNKS => bundle.chunks_bytes = payload.to_vec(),
        TAG_SAVE_SLICE => bundle.save_slice = Some(payload.to_vec()),
        TAG_MEM_DUMP => bundle.mem_dump = Some(payload.to_vec()),
        _ => return Err(BundleError::Corrupt("unknown section tag")),
    }
    Ok(())
}

fn finish(c: &Cursor<'_>) -> Result<(), BundleError> {
    if c.at == c.bytes.len() {
        Ok(())
    } else {
        Err(BundleError::Corrupt("trailing bytes in section"))
    }
}
