//! 存档小端基础读写辅助函数与游标读取器。
use crate::types::CodecError;
use mw_coord::Coord;
use mw_world::BlockPos;

pub(crate) fn put_u16(out: &mut Vec<u8>, v: u16) {
    out.extend_from_slice(&v.to_le_bytes());
}

pub(crate) fn put_u32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

pub(crate) fn put_i32(out: &mut Vec<u8>, v: i32) {
    out.extend_from_slice(&v.to_le_bytes());
}

pub(crate) fn put_u64(out: &mut Vec<u8>, v: u64) {
    out.extend_from_slice(&v.to_le_bytes());
}

pub(crate) fn put_f64(out: &mut Vec<u8>, v: f64) {
    out.extend_from_slice(&v.to_le_bytes());
}

pub(crate) fn put_pos(out: &mut Vec<u8>, p: BlockPos) {
    for c in [p.x, p.y, p.z] {
        out.extend_from_slice(&(i64::from(c)).to_le_bytes());
    }
}

pub(crate) fn take_bounded_len(r: &mut Reader<'_>, max: usize) -> Result<usize, CodecError> {
    let n = r.take_u32()? as usize;
    if n > max {
        return Err(CodecError::InvalidData("条目数量超出安全上限".into()));
    }
    Ok(n)
}

pub(crate) fn take_pos(r: &mut Reader<'_>) -> Result<BlockPos, CodecError> {
    let mut coords = [0 as Coord; 3];
    for slot in &mut coords {
        let raw = r.take_i64()?;
        *slot = Coord::try_from(raw)
            .map_err(|_| CodecError::InvalidData("坐标超出当前平台范围".into()))?;
    }
    Ok(BlockPos::new(coords[0], coords[1], coords[2]))
}

pub(crate) struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    pub(crate) fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, at: 0 }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.at == self.bytes.len()
    }

    pub(crate) fn take_slice(&mut self, n: usize) -> Result<&'a [u8], CodecError> {
        let end = self.at.checked_add(n).ok_or(CodecError::Truncated)?;
        let slice = self.bytes.get(self.at..end).ok_or(CodecError::Truncated)?;
        self.at = end;
        Ok(slice)
    }

    pub(crate) fn take_u8(&mut self) -> Result<u8, CodecError> {
        Ok(self.take_slice(1)?[0])
    }

    pub(crate) fn take_u16(&mut self) -> Result<u16, CodecError> {
        Ok(u16::from_le_bytes(self.take_slice(2)?.try_into().unwrap()))
    }

    pub(crate) fn take_u32(&mut self) -> Result<u32, CodecError> {
        Ok(u32::from_le_bytes(self.take_slice(4)?.try_into().unwrap()))
    }

    pub(crate) fn take_i32(&mut self) -> Result<i32, CodecError> {
        Ok(i32::from_le_bytes(self.take_slice(4)?.try_into().unwrap()))
    }

    pub(crate) fn take_u64(&mut self) -> Result<u64, CodecError> {
        Ok(u64::from_le_bytes(self.take_slice(8)?.try_into().unwrap()))
    }

    pub(crate) fn take_i64(&mut self) -> Result<i64, CodecError> {
        Ok(i64::from_le_bytes(self.take_slice(8)?.try_into().unwrap()))
    }

    pub(crate) fn take_f64(&mut self) -> Result<f64, CodecError> {
        Ok(f64::from_le_bytes(self.take_slice(8)?.try_into().unwrap()))
    }
}
