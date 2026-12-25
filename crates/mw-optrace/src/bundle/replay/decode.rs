//! `MWREPLAY` 严格有界解码器：拒绝截断、尾部字节、非法 UTF-8、路径穿越与超限声明。

use super::codec::{check_presence, ReplayError, HEADER_BYTES, MAGIC, VERSION};
use super::{
    validate_rel_path, ExpectedStep, PresenceStep, ReplayBundle, ReplayStep, SliceFile,
    MAX_REPLAY_CHUNKS, MAX_REPLAY_CMD_BYTES, MAX_REPLAY_DOMAINS, MAX_REPLAY_DOMAIN_BYTES,
    MAX_REPLAY_DOMAIN_NAME, MAX_REPLAY_FILES, MAX_REPLAY_FILE_BYTES, MAX_REPLAY_PACKS,
    MAX_REPLAY_PACK_LEN, MAX_REPLAY_PATH_LEN, MAX_REPLAY_STEPS, MAX_REPLAY_TOTAL_BYTES,
    MAX_TICK_MS,
};
use crate::{decode_server, SERVER_RECORD_BYTES};
use std::collections::{BTreeMap, BTreeSet};

struct Cursor<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Cursor<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], ReplayError> {
        let end = self
            .at
            .checked_add(n)
            .ok_or(ReplayError::Corrupt("offset overflow"))?;
        let slice = self
            .bytes
            .get(self.at..end)
            .ok_or(ReplayError::Corrupt("unexpected eof"))?;
        self.at = end;
        Ok(slice)
    }

    fn u8(&mut self) -> Result<u8, ReplayError> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16, ReplayError> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }
    fn u32(&mut self) -> Result<u32, ReplayError> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn u64(&mut self) -> Result<u64, ReplayError> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
    fn i64(&mut self) -> Result<i64, ReplayError> {
        Ok(i64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
    fn f32(&mut self) -> Result<f32, ReplayError> {
        Ok(f32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn f64(&mut self) -> Result<f64, ReplayError> {
        Ok(f64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
    fn vec3_i64(&mut self) -> Result<[i64; 3], ReplayError> {
        Ok([self.i64()?, self.i64()?, self.i64()?])
    }

    fn text(&mut self, max: usize) -> Result<String, ReplayError> {
        let len = usize::from(self.u16()?);
        if len > max {
            return Err(ReplayError::TooLarge);
        }
        let raw = self.take(len)?;
        std::str::from_utf8(raw)
            .map(str::to_owned)
            .map_err(|_| ReplayError::Corrupt("invalid utf-8"))
    }

    fn count(&mut self, n: usize, max: usize, min_bytes: usize) -> Result<usize, ReplayError> {
        if n > max {
            return Err(ReplayError::TooLarge);
        }
        let rem = self.bytes.len().saturating_sub(self.at);
        if n > rem / min_bytes.max(1) {
            return Err(ReplayError::Corrupt("count exceeds remaining bytes"));
        }
        Ok(n)
    }
}

/// 严格有界解码 `MWREPLAY` 字节流；任何损坏、越界、尾部字节或畸形输入都返回 [`ReplayError`]。
pub fn decode(bytes: &[u8]) -> Result<ReplayBundle, ReplayError> {
    if bytes.len() < HEADER_BYTES || &bytes[..8] != MAGIC {
        return Err(ReplayError::Magic);
    }
    let mut c = Cursor { bytes, at: 8 };
    let version = c.u16()?;
    if version != VERSION {
        return Err(ReplayError::Version(version));
    }
    if c.u16()? != 0 || c.u32()? != 0 {
        return Err(ReplayError::Corrupt("non-zero reserved header field"));
    }
    if c.u64()? != bytes.len() as u64 {
        return Err(ReplayError::Corrupt("length mismatch"));
    }

    let tick_ms = c.u32()?;
    if tick_ms == 0 || tick_ms > MAX_TICK_MS {
        return Err(ReplayError::Corrupt("invalid tick_ms"));
    }
    let player_id = c.u64()?;
    let spawn = c.vec3_i64()?;

    let pack_n = usize::from(c.u16()?);
    let pack_n = c.count(pack_n, MAX_REPLAY_PACKS, 2)?;
    let mut packs = Vec::with_capacity(pack_n);
    for _ in 0..pack_n {
        packs.push(c.text(MAX_REPLAY_PACK_LEN)?);
    }

    let chunk_n = c.u32()? as usize;
    let chunk_n = c.count(chunk_n, MAX_REPLAY_CHUNKS, 24)?;
    let mut chunks = Vec::with_capacity(chunk_n);
    for _ in 0..chunk_n {
        chunks.push(c.vec3_i64()?);
    }

    let files = decode_files(&mut c)?;
    let steps = decode_steps(&mut c)?;

    if c.at != bytes.len() {
        return Err(ReplayError::Corrupt("trailing bytes"));
    }
    Ok(ReplayBundle {
        tick_ms,
        player_id,
        spawn,
        packs,
        chunks,
        files,
        steps,
    })
}

fn decode_files(c: &mut Cursor<'_>) -> Result<Vec<SliceFile>, ReplayError> {
    let file_n = c.u32()? as usize;
    let file_n = c.count(file_n, MAX_REPLAY_FILES, 7)?;
    let mut files = Vec::with_capacity(file_n);
    let mut seen = BTreeSet::new();
    let mut total_bytes = 0usize;
    for _ in 0..file_n {
        let path = c.text(MAX_REPLAY_PATH_LEN)?;
        validate_rel_path(&path)?;
        if !seen.insert(path.clone()) {
            return Err(ReplayError::Corrupt("duplicate slice path"));
        }
        let len = c.u32()? as usize;
        if len > MAX_REPLAY_FILE_BYTES {
            return Err(ReplayError::TooLarge);
        }
        total_bytes = total_bytes.checked_add(len).ok_or(ReplayError::TooLarge)?;
        if total_bytes > MAX_REPLAY_TOTAL_BYTES {
            return Err(ReplayError::TooLarge);
        }
        let data = c.take(len)?.to_vec();
        files.push(SliceFile { path, bytes: data });
    }
    Ok(files)
}

fn decode_steps(c: &mut Cursor<'_>) -> Result<Vec<ReplayStep>, ReplayError> {
    let step_n = c.u32()? as usize;
    let step_n = c.count(step_n, MAX_REPLAY_STEPS, 20)?;
    let mut steps = Vec::with_capacity(step_n);
    let mut prev_ms = 0u64;
    for idx in 0..step_n {
        let game_ms = c.u64()?;
        if idx > 0 && game_ms < prev_ms {
            return Err(ReplayError::Corrupt("non-monotonic game_ms"));
        }
        prev_ms = game_ms;
        let op = c.u64()?;
        if op == 0 {
            return Err(ReplayError::Corrupt("zero op id"));
        }
        let flags = c.u8()?;
        if flags & !3 != 0 {
            return Err(ReplayError::Corrupt("invalid step flags"));
        }
        let cmd_len = usize::from(c.u16()?);
        if cmd_len == 0 || cmd_len > MAX_REPLAY_CMD_BYTES {
            return Err(ReplayError::Corrupt("invalid cmd_bytes length"));
        }
        let cmd_bytes = c.take(cmd_len)?.to_vec();
        let presence = if flags & 1 != 0 {
            let p = PresenceStep {
                feet: [c.f64()?, c.f64()?, c.f64()?],
                yaw: c.f32()?,
                pitch: c.f32()?,
            };
            check_presence(&p)?;
            Some(p)
        } else {
            None
        };
        let expected = if flags & 2 != 0 {
            let raw_srv = c.take(SERVER_RECORD_BYTES)?;
            let server = decode_server(raw_srv)
                .map_err(|_| ReplayError::Corrupt("invalid server record"))?[0];
            let dom_n = usize::from(c.u16()?);
            let dom_n = c.count(dom_n, MAX_REPLAY_DOMAINS, 6)?;
            let mut domains = BTreeMap::new();
            for _ in 0..dom_n {
                let name = c.text(MAX_REPLAY_DOMAIN_NAME)?;
                let len = c.u32()? as usize;
                if len > MAX_REPLAY_DOMAIN_BYTES {
                    return Err(ReplayError::TooLarge);
                }
                let data = c.take(len)?.to_vec();
                if domains.insert(name, data).is_some() {
                    return Err(ReplayError::Corrupt("duplicate domain name"));
                }
            }
            Some(ExpectedStep { server, domains })
        } else {
            None
        };
        steps.push(ReplayStep {
            game_ms,
            op,
            cmd_bytes,
            presence,
            expected,
        });
    }
    Ok(steps)
}
