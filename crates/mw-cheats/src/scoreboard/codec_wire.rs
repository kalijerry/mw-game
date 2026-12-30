//! 计分板/队伍/Boss 血条二进制编解码的底层读写与 CRC32 校验。

use super::codec::ScoreCodecError;

pub(super) const MAGIC: &[u8; 4] = b"MWSC";
pub(super) const FORMAT_VERSION: u16 = 1;
pub(super) const MAX_TEXT_LEN: usize = 256;

/// 计算 IEEE CRC32 校验和（多项式 `0xEDB88320`）。
pub(super) fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFF_u32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320_u32 & mask);
        }
    }
    !crc
}

pub(super) struct Writer {
    buf: Vec<u8>,
}

impl Writer {
    pub(super) fn new() -> Self {
        Self {
            buf: Vec::with_capacity(64),
        }
    }

    pub(super) fn push_u8(&mut self, value: u8) {
        self.buf.push(value);
    }

    pub(super) fn push_bool(&mut self, value: bool) {
        self.push_u8(u8::from(value));
    }

    pub(super) fn push_u16(&mut self, value: u16) {
        self.buf.extend_from_slice(&value.to_le_bytes());
    }

    pub(super) fn push_u32(&mut self, value: u32) {
        self.buf.extend_from_slice(&value.to_le_bytes());
    }

    pub(super) fn push_i64(&mut self, value: i64) {
        self.buf.extend_from_slice(&value.to_le_bytes());
    }

    pub(super) fn push_u64(&mut self, value: u64) {
        self.buf.extend_from_slice(&value.to_le_bytes());
    }

    pub(super) fn push_raw(&mut self, bytes: &[u8]) {
        self.buf.extend_from_slice(bytes);
    }

    pub(super) fn push_str(
        &mut self,
        value: &str,
        max_len: usize,
        field: &str,
    ) -> Result<(), ScoreCodecError> {
        if value.len() > max_len {
            return Err(ScoreCodecError(format!(
                "{field} exceeds {max_len} bytes: {}",
                value.len()
            )));
        }
        let len = u32::try_from(value.len())
            .map_err(|_| ScoreCodecError(format!("{field} length overflow")))?;
        self.push_u32(len);
        self.buf.extend_from_slice(value.as_bytes());
        Ok(())
    }

    pub(super) fn push_opt_str(
        &mut self,
        value: Option<&str>,
        max_len: usize,
        field: &str,
    ) -> Result<(), ScoreCodecError> {
        match value {
            None => {
                self.push_u8(0);
                Ok(())
            }
            Some(text) => {
                self.push_u8(1);
                self.push_str(text, max_len, field)
            }
        }
    }

    pub(super) fn push_count(
        &mut self,
        count: usize,
        max_count: usize,
        field: &str,
    ) -> Result<(), ScoreCodecError> {
        if count > max_count {
            return Err(ScoreCodecError(format!(
                "{field} count {count} exceeds limit {max_count}"
            )));
        }
        let len =
            u32::try_from(count).map_err(|_| ScoreCodecError(format!("{field} count overflow")))?;
        self.push_u32(len);
        Ok(())
    }

    pub(super) fn finish_with_crc(mut self) -> Vec<u8> {
        let checksum = crc32(&self.buf);
        self.push_u32(checksum);
        self.buf
    }
}

pub(super) struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    pub(super) fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.pos == self.buf.len()
    }

    fn take(&mut self, len: usize, field: &str) -> Result<&'a [u8], ScoreCodecError> {
        let end = self
            .pos
            .checked_add(len)
            .ok_or_else(|| ScoreCodecError(format!("{field} read overflow")))?;
        let slice = self
            .buf
            .get(self.pos..end)
            .ok_or_else(|| ScoreCodecError(format!("truncated payload at {field}")))?;
        self.pos = end;
        Ok(slice)
    }

    pub(super) fn read_u8(&mut self, field: &str) -> Result<u8, ScoreCodecError> {
        Ok(self.take(1, field)?[0])
    }

    pub(super) fn read_bool(&mut self, field: &str) -> Result<bool, ScoreCodecError> {
        match self.read_u8(field)? {
            0 => Ok(false),
            1 => Ok(true),
            other => Err(ScoreCodecError(format!(
                "invalid bool for {field}: {other}"
            ))),
        }
    }

    pub(super) fn read_u16(&mut self, field: &str) -> Result<u16, ScoreCodecError> {
        let bytes = self.take(2, field)?;
        Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
    }

    pub(super) fn read_u32(&mut self, field: &str) -> Result<u32, ScoreCodecError> {
        let bytes = self.take(4, field)?;
        Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    pub(super) fn read_i64(&mut self, field: &str) -> Result<i64, ScoreCodecError> {
        let bytes = self.take(8, field)?;
        let arr: [u8; 8] = bytes
            .try_into()
            .map_err(|_| ScoreCodecError(format!("truncated {field}")))?;
        Ok(i64::from_le_bytes(arr))
    }

    pub(super) fn read_u64(&mut self, field: &str) -> Result<u64, ScoreCodecError> {
        let bytes = self.take(8, field)?;
        let arr: [u8; 8] = bytes
            .try_into()
            .map_err(|_| ScoreCodecError(format!("truncated {field}")))?;
        Ok(u64::from_le_bytes(arr))
    }

    pub(super) fn read_magic(&mut self) -> Result<[u8; 4], ScoreCodecError> {
        let bytes = self.take(4, "magic")?;
        Ok([bytes[0], bytes[1], bytes[2], bytes[3]])
    }

    pub(super) fn read_count(
        &mut self,
        max_count: usize,
        field: &str,
    ) -> Result<usize, ScoreCodecError> {
        let raw = self.read_u32(field)? as usize;
        if raw > max_count {
            return Err(ScoreCodecError(format!(
                "{field} count {raw} exceeds limit {max_count}"
            )));
        }
        Ok(raw)
    }

    pub(super) fn read_str(
        &mut self,
        max_len: usize,
        field: &str,
    ) -> Result<String, ScoreCodecError> {
        let len = self.read_u32(field)? as usize;
        if len > max_len {
            return Err(ScoreCodecError(format!(
                "{field} length {len} exceeds limit {max_len}"
            )));
        }
        let bytes = self.take(len, field)?;
        std::str::from_utf8(bytes)
            .map(str::to_owned)
            .map_err(|_| ScoreCodecError(format!("invalid utf-8 in {field}")))
    }

    pub(super) fn read_opt_str(
        &mut self,
        max_len: usize,
        field: &str,
    ) -> Result<Option<String>, ScoreCodecError> {
        match self.read_u8(field)? {
            0 => Ok(None),
            1 => Ok(Some(self.read_str(max_len, field)?)),
            other => Err(ScoreCodecError(format!(
                "invalid option tag for {field}: {other}"
            ))),
        }
    }
}

pub(super) fn check_strict_order(
    prev: &mut Option<String>,
    current: &str,
    kind: &str,
) -> Result<(), ScoreCodecError> {
    if let Some(last) = prev.as_deref() {
        if current <= last {
            return Err(ScoreCodecError(format!(
                "{kind} keys must be strictly sorted and unique: {last} >= {current}"
            )));
        }
    }
    *prev = Some(current.to_owned());
    Ok(())
}
