//! 暂存差量的字节读写小工具。

pub(crate) fn put_blob(out: &mut Vec<u8>, b: &[u8]) {
    out.extend((b.len() as u32).to_le_bytes());
    out.extend(b);
}

pub(crate) struct Cur<'a>(pub(crate) &'a [u8]);

impl<'a> Cur<'a> {
    pub(crate) fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        if self.0.len() < n {
            return Err("暂存差量被截断".into());
        }
        let (head, rest) = self.0.split_at(n);
        self.0 = rest;
        Ok(head)
    }

    pub(crate) fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }

    pub(crate) fn u64(&mut self) -> Result<u64, String> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }

    pub(crate) fn f32(&mut self) -> Result<f32, String> {
        Ok(f32::from_bits(self.u32()?))
    }

    /// 读个数并核对：不超过 `max`，且剩余字节至少够每项 `min` 字节。
    pub(crate) fn count(&mut self, max: u32, min: usize) -> Result<u32, String> {
        let n = self.u32()?;
        if n > max || n as usize > self.0.len() / min {
            return Err("个数不合理或数据被截断".into());
        }
        Ok(n)
    }

    pub(crate) fn blob(&mut self) -> Result<&'a [u8], String> {
        let n = self.u32()? as usize;
        if n > 4096 {
            return Err("字段过长".into());
        }
        self.take(n)
    }

    pub(crate) fn text(&mut self) -> Result<String, String> {
        String::from_utf8(self.blob()?.to_vec()).map_err(|_| "字段非 UTF-8".to_string())
    }
}
