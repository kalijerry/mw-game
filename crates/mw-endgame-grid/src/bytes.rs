//! 快照用的小端读写，格式错误时返回说明。

/// 小端序字节写入缓冲。
#[derive(Default)]
pub struct W(pub Vec<u8>);

impl W {
    /// 写入一个 `u8` 字节。
    pub fn u8(&mut self, v: u8) -> &mut Self {
        self.0.push(v);
        self
    }
    /// 按小端序写入一个 `u32`。
    pub fn u32(&mut self, v: u32) -> &mut Self {
        self.0.extend_from_slice(&v.to_le_bytes());
        self
    }
    /// 按小端序写入一个 `u64`。
    pub fn u64(&mut self, v: u64) -> &mut Self {
        self.0.extend_from_slice(&v.to_le_bytes());
        self
    }
}

/// 小端序字节读取游标。
pub struct R<'a>(pub &'a [u8]);

impl R<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], String> {
        if self.0.len() < n {
            return Err("快照太短".into());
        }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Ok(a)
    }
    /// 读取一个 `u8` 字节。
    pub fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    /// 按小端序读取一个 `u32`。
    pub fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    /// 按小端序读取一个 `u64`。
    pub fn u64(&mut self) -> Result<u64, String> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
    /// 校验剩余字节为空，避免忽略尾部多余数据。
    pub fn end(&self) -> Result<(), String> {
        if self.0.is_empty() {
            Ok(())
        } else {
            Err("快照多出字节".into())
        }
    }
}
