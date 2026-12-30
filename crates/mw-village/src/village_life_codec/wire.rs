//! 村民作息与傀儡守护账本的底层小端字节编解码与校验错误定义。

use std::fmt;

use mw_coord::Coord;

/// 账本二进制魔数。
pub const LIFE_LEDGER_MAGIC: [u8; 4] = *b"MVLL";
/// 账本二进制格式版本。
pub const LIFE_LEDGER_VERSION: u8 = 1;

/// 账本二进制解码错误。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LifeCodecError {
    /// 魔数不匹配。
    BadMagic,
    /// 不支持的版本号。
    UnsupportedVersion(u8),
    /// 字节流被截断。
    Truncated,
    /// 末尾存在多余字节。
    TrailingBytes(usize),
    /// 枚举或布尔标签非法。
    InvalidTag {
        /// 字段名。
        field: &'static str,
        /// 非法标签值。
        value: u8,
    },
    /// 补货配额字段自相矛盾或越界。
    InvalidRestock {
        /// 当日已用次数。
        used_today: u8,
        /// 最近槽位。
        last_slot: Option<u8>,
    },
    /// 条目数超过上限。
    CountTooLarge {
        /// 字段名。
        field: &'static str,
        /// 实际数量。
        count: u32,
        /// 允许上限。
        max: usize,
    },
    /// 编号未按严格递增顺序排列或存在重复。
    UnsortedOrDuplicateId {
        /// 字段名。
        field: &'static str,
        /// 冲突编号。
        id: u64,
    },
}

impl fmt::Display for LifeCodecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadMagic => write!(f, "invalid village life ledger magic"),
            Self::UnsupportedVersion(v) => write!(f, "unsupported village life ledger version {v}"),
            Self::Truncated => write!(f, "unexpected end of village life ledger bytes"),
            Self::TrailingBytes(n) => write!(f, "{n} trailing bytes in village life ledger"),
            Self::InvalidTag { field, value } => {
                write!(f, "invalid tag {value} for field {field}")
            }
            Self::InvalidRestock {
                used_today,
                last_slot,
            } => write!(
                f,
                "invalid restock state: used_today={used_today}, last_slot={last_slot:?}"
            ),
            Self::CountTooLarge { field, count, max } => {
                write!(f, "count {count} exceeds limit {max} for field {field}")
            }
            Self::UnsortedOrDuplicateId { field, id } => {
                write!(f, "unsorted or duplicate id {id} in field {field}")
            }
        }
    }
}

impl std::error::Error for LifeCodecError {}

/// 确定性小端字节写入器。
#[derive(Default)]
pub(crate) struct Writer {
    buf: Vec<u8>,
}

impl Writer {
    pub(crate) fn with_capacity(cap: usize) -> Self {
        Self {
            buf: Vec::with_capacity(cap),
        }
    }

    pub(crate) fn finish(self) -> Vec<u8> {
        self.buf
    }

    pub(crate) fn bytes(&mut self, data: &[u8]) {
        self.buf.extend_from_slice(data);
    }

    pub(crate) fn u8(&mut self, value: u8) {
        self.buf.push(value);
    }

    pub(crate) fn bool(&mut self, value: bool) {
        self.u8(u8::from(value));
    }

    pub(crate) fn u16(&mut self, value: u16) {
        self.buf.extend_from_slice(&value.to_le_bytes());
    }

    pub(crate) fn u32(&mut self, value: u32) {
        self.buf.extend_from_slice(&value.to_le_bytes());
    }

    pub(crate) fn u64(&mut self, value: u64) {
        self.buf.extend_from_slice(&value.to_le_bytes());
    }

    pub(crate) fn coord(&mut self, value: Coord) {
        self.buf.extend_from_slice(&value.to_le_bytes());
    }

    pub(crate) fn pos(&mut self, pos: [Coord; 3]) {
        self.coord(pos[0]);
        self.coord(pos[1]);
        self.coord(pos[2]);
    }

    pub(crate) fn opt_pos(&mut self, pos: Option<[Coord; 3]>) {
        match pos {
            None => self.u8(0),
            Some(p) => {
                self.u8(1);
                self.pos(p);
            }
        }
    }

    pub(crate) fn opt_u64(&mut self, value: Option<u64>) {
        match value {
            None => self.u8(0),
            Some(v) => {
                self.u8(1);
                self.u64(v);
            }
        }
    }
}

/// 带边界与严格标签检查的小端字节读取器。
pub(crate) struct Reader<'a> {
    data: &'a [u8],
    offset: usize,
}

impl<'a> Reader<'a> {
    pub(crate) const fn new(data: &'a [u8]) -> Self {
        Self { data, offset: 0 }
    }

    pub(crate) const fn remaining(&self) -> usize {
        self.data.len().saturating_sub(self.offset)
    }

    pub(crate) fn take<const N: usize>(&mut self) -> Result<[u8; N], LifeCodecError> {
        let end = self
            .offset
            .checked_add(N)
            .ok_or(LifeCodecError::Truncated)?;
        let slice = self
            .data
            .get(self.offset..end)
            .ok_or(LifeCodecError::Truncated)?;
        let mut out = [0u8; N];
        out.copy_from_slice(slice);
        self.offset = end;
        Ok(out)
    }

    pub(crate) fn u8(&mut self) -> Result<u8, LifeCodecError> {
        Ok(self.take::<1>()?[0])
    }

    pub(crate) fn bool(&mut self, field: &'static str) -> Result<bool, LifeCodecError> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            value => Err(LifeCodecError::InvalidTag { field, value }),
        }
    }

    pub(crate) fn u16(&mut self) -> Result<u16, LifeCodecError> {
        Ok(u16::from_le_bytes(self.take::<2>()?))
    }

    pub(crate) fn u32(&mut self) -> Result<u32, LifeCodecError> {
        Ok(u32::from_le_bytes(self.take::<4>()?))
    }

    pub(crate) fn u64(&mut self) -> Result<u64, LifeCodecError> {
        Ok(u64::from_le_bytes(self.take::<8>()?))
    }

    pub(crate) fn coord(&mut self) -> Result<Coord, LifeCodecError> {
        Ok(Coord::from_le_bytes(self.take::<8>()?))
    }

    pub(crate) fn pos(&mut self) -> Result<[Coord; 3], LifeCodecError> {
        Ok([self.coord()?, self.coord()?, self.coord()?])
    }

    pub(crate) fn opt_pos(
        &mut self,
        field: &'static str,
    ) -> Result<Option<[Coord; 3]>, LifeCodecError> {
        match self.u8()? {
            0 => Ok(None),
            1 => Ok(Some(self.pos()?)),
            value => Err(LifeCodecError::InvalidTag { field, value }),
        }
    }

    pub(crate) fn opt_u64(&mut self, field: &'static str) -> Result<Option<u64>, LifeCodecError> {
        match self.u8()? {
            0 => Ok(None),
            1 => Ok(Some(self.u64()?)),
            value => Err(LifeCodecError::InvalidTag { field, value }),
        }
    }

    pub(crate) fn count(
        &mut self,
        field: &'static str,
        max: usize,
    ) -> Result<usize, LifeCodecError> {
        let raw = self.u32()?;
        let count = usize::try_from(raw).map_err(|_| LifeCodecError::CountTooLarge {
            field,
            count: raw,
            max,
        })?;
        if count > max {
            return Err(LifeCodecError::CountTooLarge {
                field,
                count: raw,
                max,
            });
        }
        Ok(count)
    }
}
