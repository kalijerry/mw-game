//! 洁净室诊断快照二进制读写游标与校验和工具。

use mw_world::{BlockPos, Coord};

use crate::diag_codec_types::{DiagCodecError, DIAG_MAX_COORDS, DIAG_MAX_TEXT_BYTES};

const CHECKSUM_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const CHECKSUM_PRIME: u64 = 0x0000_0100_0000_01b3;

pub(crate) const CHECKSUM_BYTES: usize = 8;

pub(crate) fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = CHECKSUM_OFFSET_BASIS;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(CHECKSUM_PRIME);
    }
    hash
}

pub(crate) fn write_u32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_le_bytes());
}

pub(crate) fn write_u64(out: &mut Vec<u8>, value: u64) {
    out.extend_from_slice(&value.to_le_bytes());
}

pub(crate) fn write_pos(out: &mut Vec<u8>, pos: BlockPos) {
    out.extend_from_slice(&pos.x.to_le_bytes());
    out.extend_from_slice(&pos.y.to_le_bytes());
    out.extend_from_slice(&pos.z.to_le_bytes());
}

pub(crate) fn write_coords(out: &mut Vec<u8>, coords: &[BlockPos]) {
    write_u32(out, coords.len() as u32);
    for &pos in coords {
        write_pos(out, pos);
    }
}

pub(crate) fn write_text(out: &mut Vec<u8>, text: &str) {
    let raw = text.as_bytes();
    out.extend_from_slice(&(raw.len() as u16).to_le_bytes());
    out.extend_from_slice(raw);
}

pub(crate) fn read_count(
    cur: &mut Cursor<'_>,
    field: &'static str,
    max: usize,
) -> Result<usize, DiagCodecError> {
    let count = cur.read_u32()? as usize;
    if count > max {
        return Err(DiagCodecError::CountLimitExceeded { field, count, max });
    }
    Ok(count)
}

pub(crate) fn read_pos(cur: &mut Cursor<'_>) -> Result<BlockPos, DiagCodecError> {
    let x = Coord::from_le_bytes(cur.read_array::<8>()?);
    let y = Coord::from_le_bytes(cur.read_array::<8>()?);
    let z = Coord::from_le_bytes(cur.read_array::<8>()?);
    Ok(BlockPos::new(x, y, z))
}

pub(crate) fn read_coords(
    cur: &mut Cursor<'_>,
    field: &'static str,
) -> Result<Vec<BlockPos>, DiagCodecError> {
    let count = read_count(cur, field, DIAG_MAX_COORDS)?;
    let mut coords = Vec::with_capacity(count);
    for _ in 0..count {
        coords.push(read_pos(cur)?);
    }
    Ok(coords)
}

pub(crate) fn read_text(cur: &mut Cursor<'_>) -> Result<String, DiagCodecError> {
    let len = u16::from_le_bytes(cur.read_array::<2>()?) as usize;
    if len > DIAG_MAX_TEXT_BYTES {
        return Err(DiagCodecError::InvalidText);
    }
    let raw = cur.read_bytes(len)?;
    std::str::from_utf8(raw)
        .map(str::to_owned)
        .map_err(|_| DiagCodecError::InvalidText)
}

pub(crate) struct Cursor<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    pub(crate) fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, pos: 0 }
    }

    pub(crate) fn remaining(&self) -> usize {
        self.bytes.len().saturating_sub(self.pos)
    }

    pub(crate) fn read_bytes(&mut self, len: usize) -> Result<&'a [u8], DiagCodecError> {
        let end = self.pos.checked_add(len).ok_or(DiagCodecError::Truncated)?;
        let slice = self
            .bytes
            .get(self.pos..end)
            .ok_or(DiagCodecError::Truncated)?;
        self.pos = end;
        Ok(slice)
    }

    pub(crate) fn read_array<const N: usize>(&mut self) -> Result<[u8; N], DiagCodecError> {
        self.read_bytes(N)?
            .try_into()
            .map_err(|_| DiagCodecError::Truncated)
    }

    pub(crate) fn read_u8(&mut self) -> Result<u8, DiagCodecError> {
        Ok(self.read_array::<1>()?[0])
    }

    pub(crate) fn read_u32(&mut self) -> Result<u32, DiagCodecError> {
        Ok(u32::from_le_bytes(self.read_array::<4>()?))
    }

    pub(crate) fn read_u64(&mut self) -> Result<u64, DiagCodecError> {
        Ok(u64::from_le_bytes(self.read_array::<8>()?))
    }
}
