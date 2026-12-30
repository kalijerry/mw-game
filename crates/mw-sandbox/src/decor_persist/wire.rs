//! 确定性小端二进制读写原语。

use super::{DecorPersistError, DECOR_PERSIST_MAGIC, DECOR_PERSIST_VERSION, MAX_DECOR_STR_BYTES};

pub(super) struct Writer {
    buf: Vec<u8>,
}

impl Writer {
    pub(super) fn new_record(tag: u8) -> Self {
        let mut buf = Vec::with_capacity(64);
        buf.extend_from_slice(DECOR_PERSIST_MAGIC);
        buf.push(DECOR_PERSIST_VERSION);
        buf.push(tag);
        Self { buf }
    }

    pub(super) fn finish(self) -> Vec<u8> {
        self.buf
    }

    pub(super) fn put_u8(&mut self, v: u8) {
        self.buf.push(v);
    }

    pub(super) fn put_bool(&mut self, v: bool) {
        self.buf.push(u8::from(v));
    }

    pub(super) fn put_u16(&mut self, v: u16) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    pub(super) fn put_i64(&mut self, v: i64) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    pub(super) fn put_str(&mut self, s: &str) {
        let len = s.len().min(u16::MAX as usize) as u16;
        self.put_u16(len);
        self.buf.extend_from_slice(&s.as_bytes()[..len as usize]);
    }

    pub(super) fn put_opt_str(&mut self, s: Option<&str>) {
        match s {
            Some(v) => {
                self.put_bool(true);
                self.put_str(v);
            }
            None => self.put_bool(false),
        }
    }
}

pub(super) struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    pub(super) fn new_record(
        bytes: &'a [u8],
        expected_tag: u8,
        kind: &'static str,
    ) -> Result<Self, DecorPersistError> {
        let mut r = Self {
            data: bytes,
            pos: 0,
        };
        let magic = r.take_bytes(DECOR_PERSIST_MAGIC.len())?;
        if magic != DECOR_PERSIST_MAGIC {
            return Err(DecorPersistError::BadHeader);
        }
        let ver = r.take_u8()?;
        if ver != DECOR_PERSIST_VERSION {
            return Err(DecorPersistError::UnsupportedVersion(ver));
        }
        let tag = r.take_u8()?;
        if tag != expected_tag {
            return Err(DecorPersistError::InvalidTag(kind, tag));
        }
        Ok(r)
    }

    pub(super) fn finish(self) -> Result<(), DecorPersistError> {
        let rem = self.data.len() - self.pos;
        if rem != 0 {
            return Err(DecorPersistError::TrailingBytes(rem));
        }
        Ok(())
    }

    pub(super) fn take_bytes(&mut self, len: usize) -> Result<&'a [u8], DecorPersistError> {
        let end = self
            .pos
            .checked_add(len)
            .ok_or(DecorPersistError::UnexpectedEof)?;
        let slice = self
            .data
            .get(self.pos..end)
            .ok_or(DecorPersistError::UnexpectedEof)?;
        self.pos = end;
        Ok(slice)
    }

    pub(super) fn take_u8(&mut self) -> Result<u8, DecorPersistError> {
        Ok(self.take_bytes(1)?[0])
    }

    pub(super) fn take_bool(&mut self) -> Result<bool, DecorPersistError> {
        match self.take_u8()? {
            0 => Ok(false),
            1 => Ok(true),
            other => Err(DecorPersistError::InvalidBool(other)),
        }
    }

    pub(super) fn take_u16(&mut self) -> Result<u16, DecorPersistError> {
        let b = self.take_bytes(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    pub(super) fn take_i64(&mut self) -> Result<i64, DecorPersistError> {
        let b = self.take_bytes(8)?;
        Ok(i64::from_le_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }

    pub(super) fn take_str(&mut self) -> Result<String, DecorPersistError> {
        let len = usize::from(self.take_u16()?);
        if len > MAX_DECOR_STR_BYTES {
            return Err(DecorPersistError::StringTooLong {
                got: len,
                max: MAX_DECOR_STR_BYTES,
            });
        }
        let raw = self.take_bytes(len)?;
        std::str::from_utf8(raw)
            .map(str::to_owned)
            .map_err(|_| DecorPersistError::InvalidUtf8)
    }

    pub(super) fn take_non_empty_str(&mut self) -> Result<String, DecorPersistError> {
        let s = self.take_str()?;
        if s.is_empty() {
            return Err(DecorPersistError::EmptyItemKey);
        }
        Ok(s)
    }

    pub(super) fn take_opt_non_empty_str(&mut self) -> Result<Option<String>, DecorPersistError> {
        if self.take_bool()? {
            Ok(Some(self.take_non_empty_str()?))
        } else {
            Ok(None)
        }
    }
}
