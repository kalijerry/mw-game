//! 遗迹运行时存档的底层字节编解码原语与错误类型。
//!
//! 全程使用小端序定长整数与显式长度上限校验，不含外部依赖或 `unsafe`。

use std::fmt;

use mw_world::{BlockPos, Coord};

/// 存档魔数（4 字节 ASCII）。
pub const RUINS_PERSIST_MAGIC: [u8; 4] = *b"MWRP";

/// 当前存档格式版本号。
pub const RUINS_PERSIST_VERSION: u16 = 1;

/// 单类记录条数上限，防止损坏数据触发大内存分配。
pub const MAX_PERSIST_ENTRIES: u32 = 65_536;

/// 单个字符串字节长度上限。
pub const MAX_PERSIST_STRING_BYTES: u32 = 256;

/// 存档编解码与版本校验错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PersistCodecError {
    InvalidMagic,
    UnsupportedVersion {
        found: u16,
        expected: u16,
    },
    Truncated {
        field: &'static str,
    },
    TrailingBytes {
        count: usize,
    },
    InvalidTag {
        field: &'static str,
        value: u8,
    },
    InvalidUtf8 {
        field: &'static str,
    },
    InvalidValue {
        field: &'static str,
    },
    CountLimitExceeded {
        field: &'static str,
        count: u32,
        max: u32,
    },
}

impl fmt::Display for PersistCodecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMagic => write!(f, "invalid ruins persist magic header"),
            Self::UnsupportedVersion { found, expected } => {
                write!(
                    f,
                    "unsupported ruins persist version {found}, expected {expected}"
                )
            }
            Self::Truncated { field } => write!(f, "truncated field: {field}"),
            Self::TrailingBytes { count } => write!(f, "unexpected {count} trailing bytes"),
            Self::InvalidTag { field, value } => {
                write!(f, "invalid tag {value} for field: {field}")
            }
            Self::InvalidUtf8 { field } => write!(f, "invalid utf-8 in field: {field}"),
            Self::InvalidValue { field } => write!(f, "invalid value in field: {field}"),
            Self::CountLimitExceeded { field, count, max } => {
                write!(f, "count {count} exceeds limit {max} for field: {field}")
            }
        }
    }
}

impl std::error::Error for PersistCodecError {}

/// 小端序字节写入器。
pub(crate) struct WireWriter {
    buf: Vec<u8>,
}

impl WireWriter {
    pub(crate) fn new() -> Self {
        Self { buf: Vec::new() }
    }

    pub(crate) fn finish(self) -> Vec<u8> {
        self.buf
    }

    pub(crate) fn write_bytes(&mut self, bytes: &[u8]) {
        self.buf.extend_from_slice(bytes);
    }

    pub(crate) fn write_u8(&mut self, v: u8) {
        self.buf.push(v);
    }

    pub(crate) fn write_bool(&mut self, v: bool) {
        self.write_u8(u8::from(v));
    }

    pub(crate) fn write_u16(&mut self, v: u16) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    pub(crate) fn write_u32(&mut self, v: u32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    pub(crate) fn write_u64(&mut self, v: u64) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    pub(crate) fn write_i64(&mut self, v: i64) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    pub(crate) fn write_coord(&mut self, v: Coord) {
        self.write_i64(v);
    }

    pub(crate) fn write_pos(&mut self, pos: BlockPos) {
        self.write_coord(pos.x);
        self.write_coord(pos.y);
        self.write_coord(pos.z);
    }

    pub(crate) fn write_count(
        &mut self,
        len: usize,
        field: &'static str,
    ) -> Result<(), PersistCodecError> {
        let count = u32::try_from(len).map_err(|_| PersistCodecError::CountLimitExceeded {
            field,
            count: u32::MAX,
            max: MAX_PERSIST_ENTRIES,
        })?;
        if count > MAX_PERSIST_ENTRIES {
            return Err(PersistCodecError::CountLimitExceeded {
                field,
                count,
                max: MAX_PERSIST_ENTRIES,
            });
        }
        self.write_u32(count);
        Ok(())
    }

    pub(crate) fn write_str(
        &mut self,
        s: &str,
        field: &'static str,
    ) -> Result<(), PersistCodecError> {
        let bytes = s.as_bytes();
        let len =
            u32::try_from(bytes.len()).map_err(|_| PersistCodecError::CountLimitExceeded {
                field,
                count: u32::MAX,
                max: MAX_PERSIST_STRING_BYTES,
            })?;
        if len > MAX_PERSIST_STRING_BYTES {
            return Err(PersistCodecError::CountLimitExceeded {
                field,
                count: len,
                max: MAX_PERSIST_STRING_BYTES,
            });
        }
        self.write_u32(len);
        self.write_bytes(bytes);
        Ok(())
    }
}

/// 小端序字节读取器。
pub(crate) struct WireReader<'a> {
    bytes: &'a [u8],
    offset: usize,
}

impl<'a> WireReader<'a> {
    pub(crate) fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, offset: 0 }
    }

    pub(crate) fn remaining(&self) -> usize {
        self.bytes.len().saturating_sub(self.offset)
    }

    pub(crate) fn read_slice(
        &mut self,
        len: usize,
        field: &'static str,
    ) -> Result<&'a [u8], PersistCodecError> {
        let end = self
            .offset
            .checked_add(len)
            .ok_or(PersistCodecError::Truncated { field })?;
        let slice = self
            .bytes
            .get(self.offset..end)
            .ok_or(PersistCodecError::Truncated { field })?;
        self.offset = end;
        Ok(slice)
    }

    pub(crate) fn read_array<const N: usize>(
        &mut self,
        field: &'static str,
    ) -> Result<[u8; N], PersistCodecError> {
        let slice = self.read_slice(N, field)?;
        slice
            .try_into()
            .map_err(|_| PersistCodecError::Truncated { field })
    }

    pub(crate) fn read_u8(&mut self, field: &'static str) -> Result<u8, PersistCodecError> {
        Ok(self.read_array::<1>(field)?[0])
    }

    pub(crate) fn read_bool(&mut self, field: &'static str) -> Result<bool, PersistCodecError> {
        match self.read_u8(field)? {
            0 => Ok(false),
            1 => Ok(true),
            value => Err(PersistCodecError::InvalidTag { field, value }),
        }
    }

    pub(crate) fn read_u16(&mut self, field: &'static str) -> Result<u16, PersistCodecError> {
        Ok(u16::from_le_bytes(self.read_array::<2>(field)?))
    }

    pub(crate) fn read_u32(&mut self, field: &'static str) -> Result<u32, PersistCodecError> {
        Ok(u32::from_le_bytes(self.read_array::<4>(field)?))
    }

    pub(crate) fn read_u64(&mut self, field: &'static str) -> Result<u64, PersistCodecError> {
        Ok(u64::from_le_bytes(self.read_array::<8>(field)?))
    }

    pub(crate) fn read_i64(&mut self, field: &'static str) -> Result<i64, PersistCodecError> {
        Ok(i64::from_le_bytes(self.read_array::<8>(field)?))
    }

    pub(crate) fn read_coord(&mut self, field: &'static str) -> Result<Coord, PersistCodecError> {
        self.read_i64(field)
    }

    pub(crate) fn read_pos(&mut self, field: &'static str) -> Result<BlockPos, PersistCodecError> {
        Ok(BlockPos::new(
            self.read_coord(field)?,
            self.read_coord(field)?,
            self.read_coord(field)?,
        ))
    }

    pub(crate) fn read_count(&mut self, field: &'static str) -> Result<usize, PersistCodecError> {
        let count = self.read_u32(field)?;
        if count > MAX_PERSIST_ENTRIES {
            return Err(PersistCodecError::CountLimitExceeded {
                field,
                count,
                max: MAX_PERSIST_ENTRIES,
            });
        }
        Ok(count as usize)
    }

    pub(crate) fn read_str(&mut self, field: &'static str) -> Result<String, PersistCodecError> {
        let len = self.read_u32(field)?;
        if len > MAX_PERSIST_STRING_BYTES {
            return Err(PersistCodecError::CountLimitExceeded {
                field,
                count: len,
                max: MAX_PERSIST_STRING_BYTES,
            });
        }
        let raw = self.read_slice(len as usize, field)?;
        std::str::from_utf8(raw)
            .map(str::to_owned)
            .map_err(|_| PersistCodecError::InvalidUtf8 { field })
    }
}
