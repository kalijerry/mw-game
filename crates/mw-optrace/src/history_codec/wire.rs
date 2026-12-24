//! `history_codec` 使用的小端字节读写原语。

use crate::history::truncate_utf8;
use crate::DecodeError;

pub(super) fn write_str(out: &mut Vec<u8>, s: &str, max_bytes: usize) {
    let mut trimmed = s.to_owned();
    truncate_utf8(&mut trimmed, max_bytes);
    out.extend_from_slice(&(trimmed.len() as u16).to_le_bytes());
    out.extend_from_slice(trimmed.as_bytes());
}

pub(super) fn write_opt_u32(out: &mut Vec<u8>, v: Option<u32>) {
    match v {
        None => out.push(0),
        Some(n) => {
            out.push(1);
            out.extend_from_slice(&n.to_le_bytes());
        }
    }
}

pub(super) fn write_opt_str(out: &mut Vec<u8>, s: Option<&str>, max_bytes: usize) {
    match s {
        None => out.push(0),
        Some(text) => {
            out.push(1);
            write_str(out, text, max_bytes);
        }
    }
}

pub(super) struct Reader<'a>(pub(super) &'a [u8]);

impl<'a> Reader<'a> {
    pub(super) fn rest(&self) -> &'a [u8] {
        self.0
    }

    pub(super) fn take(&mut self, n: usize) -> Result<&'a [u8], DecodeError> {
        if self.0.len() < n {
            return Err(DecodeError::Truncated);
        }
        let (head, tail) = self.0.split_at(n);
        self.0 = tail;
        Ok(head)
    }

    pub(super) fn u8(&mut self) -> Result<u8, DecodeError> {
        Ok(self.take(1)?[0])
    }

    pub(super) fn u16(&mut self) -> Result<u16, DecodeError> {
        let b: [u8; 2] = self.take(2)?.try_into().unwrap();
        Ok(u16::from_le_bytes(b))
    }

    pub(super) fn u32(&mut self) -> Result<u32, DecodeError> {
        let b: [u8; 4] = self.take(4)?.try_into().unwrap();
        Ok(u32::from_le_bytes(b))
    }

    pub(super) fn i32(&mut self) -> Result<i32, DecodeError> {
        let b: [u8; 4] = self.take(4)?.try_into().unwrap();
        Ok(i32::from_le_bytes(b))
    }

    pub(super) fn u64(&mut self) -> Result<u64, DecodeError> {
        let b: [u8; 8] = self.take(8)?.try_into().unwrap();
        Ok(u64::from_le_bytes(b))
    }

    pub(super) fn i64(&mut self) -> Result<i64, DecodeError> {
        let b: [u8; 8] = self.take(8)?.try_into().unwrap();
        Ok(i64::from_le_bytes(b))
    }

    pub(super) fn opt_u32(&mut self) -> Result<Option<u32>, DecodeError> {
        match self.u8()? {
            0 => Ok(None),
            1 => Ok(Some(self.u32()?)),
            _ => Err(DecodeError::Truncated),
        }
    }

    pub(super) fn str(&mut self, max_bytes: usize) -> Result<String, DecodeError> {
        let len = usize::from(self.u16()?);
        if len > max_bytes {
            return Err(DecodeError::Truncated);
        }
        let raw = self.take(len)?;
        std::str::from_utf8(raw)
            .map(str::to_owned)
            .map_err(|_| DecodeError::Truncated)
    }

    pub(super) fn opt_str(&mut self, max_bytes: usize) -> Result<Option<String>, DecodeError> {
        match self.u8()? {
            0 => Ok(None),
            1 => Ok(Some(self.str(max_bytes)?)),
            _ => Err(DecodeError::Truncated),
        }
    }
}
