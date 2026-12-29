//! `MWWL` v1 区块含水伴生表二进制编解码（零外部依赖，64 位 `Coord`，含 CRC32 校验）。

use std::collections::BTreeMap;
use std::io::{self, ErrorKind, Read};
use std::sync::Arc;

use crate::coords::{ChunkPos, CHUNK_VOLUME};
use crate::fluid_def::FluidInfo;
use crate::waterlog::ChunkWaterlog;

const MAGIC: &[u8; 4] = b"MWWL";
const VERSION: u8 = 1;

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ ((crc & 1).wrapping_neg() & 0xedb8_8320);
        }
    }
    !crc
}

fn invalid() -> io::Error {
    io::Error::new(ErrorKind::InvalidData, "invalid waterlog record")
}

fn take<const N: usize>(input: &mut &[u8]) -> io::Result<[u8; N]> {
    let mut b = [0u8; N];
    input.read_exact(&mut b)?;
    Ok(b)
}

/// 将区块含水伴生表编码为确定性二进制字节（`MWWL` v1，含 64 位区块坐标与 CRC32）。
pub fn encode_chunk_waterlog(pos: ChunkPos, waterlog: &ChunkWaterlog) -> io::Result<Vec<u8>> {
    if pos.origin().chunk() != pos || waterlog.len() > CHUNK_VOLUME {
        return Err(invalid());
    }
    let mut out = MAGIC.to_vec();
    out.push(VERSION);
    mw_coord::put3(&mut out, [pos.x, pos.y, pos.z]);
    out.extend((waterlog.len() as u16).to_le_bytes());
    for (&lin, &info) in waterlog.iter() {
        if usize::from(lin) >= CHUNK_VOLUME || !(1..=FluidInfo::SOURCE).contains(&info.level) {
            return Err(invalid());
        }
        out.extend(lin.to_le_bytes());
        out.push(info.kind);
        out.push(info.level);
    }
    out.extend(crc32(&out).to_le_bytes());
    Ok(out)
}

/// 解码 `MWWL` v1 区块含水伴生表，校验魔数、版本、CRC32、下标升序与液位范围。
pub fn decode_chunk_waterlog(bytes: &[u8]) -> io::Result<(ChunkPos, ChunkWaterlog)> {
    if bytes.len() < 9 || bytes.get(..4) != Some(MAGIC) || bytes.get(4) != Some(&VERSION) {
        return Err(invalid());
    }
    let (data, crc) = bytes.split_at(bytes.len() - 4);
    if crc32(data).to_le_bytes() != crc {
        return Err(invalid());
    }
    let mut input = &data[5..];
    let [x, y, z] = mw_coord::take3(&mut input).map_err(|_| invalid())?;
    let pos = ChunkPos::new(x, y, z);
    if pos.origin().chunk() != pos {
        return Err(invalid());
    }
    let count = usize::from(u16::from_le_bytes(take(&mut input)?));
    if count > CHUNK_VOLUME {
        return Err(invalid());
    }
    let mut map = BTreeMap::new();
    let mut prev: Option<u16> = None;
    for _ in 0..count {
        let lin = u16::from_le_bytes(take(&mut input)?);
        let [kind, level] = take(&mut input)?;
        if usize::from(lin) >= CHUNK_VOLUME
            || !(1..=FluidInfo::SOURCE).contains(&level)
            || prev.is_some_and(|p| p >= lin)
        {
            return Err(invalid());
        }
        prev = Some(lin);
        map.insert(lin, FluidInfo { kind, level });
    }
    if !input.is_empty() {
        return Err(invalid());
    }
    Ok((pos, Arc::new(map)))
}
