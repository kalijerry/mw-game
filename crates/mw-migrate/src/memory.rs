//! 基于内存映射的 [`SaveFs`] 实现，支持注入写入失败与崩溃点供测试使用。

use crate::{SaveError, SaveFs};
use std::collections::BTreeMap;

/// 内存文件系统适配器，可记录写入次数并模拟单次故障或崩溃。
#[derive(Debug, Default, Clone)]
pub struct MemFs {
    /// 当前保存的文件名到字节内容的映射。
    pub files: BTreeMap<String, Vec<u8>>,
    writes: usize,
    fail: Option<usize>,
    crash: Option<usize>,
}
fn io() -> SaveError {
    std::io::Error::other("injected write failure").into()
}
impl MemFs {
    /// 创建空的内存文件系统。
    pub fn new() -> Self {
        Self::default()
    }
    /// 使用给定文件映射创建内存文件系统。
    pub fn from_files(files: BTreeMap<String, Vec<u8>>) -> Self {
        Self {
            files,
            ..Self::default()
        }
    }
    /// 丢弃写计数与故障注入状态，仅保留当前文件快照重新打开。
    pub fn reopen(self) -> Self {
        Self::from_files(self.files)
    }
    /// 返回已执行的写操作（写入、改名、删除）累计次数。
    pub fn writes(&self) -> usize {
        self.writes
    }
    /// 设定在后续第 `n` 次写操作时触发一次可恢复的 I/O 失败。
    pub fn fail_on_write(&mut self, n: usize) {
        self.fail = Some(self.writes.saturating_add(n))
    }
    /// 设定在再完成 `n` 次写操作后持续返回 I/O 错误以模拟崩溃。
    pub fn crash_after_writes(&mut self, n: usize) {
        self.crash = Some(self.writes.saturating_add(n))
    }
    fn live(&self) -> Result<(), SaveError> {
        if self.crash == Some(self.writes) {
            return Err(io());
        }
        Ok(())
    }
    fn before(&mut self) -> Result<(), SaveError> {
        self.live()?;
        if self.fail == Some(self.writes + 1) {
            self.fail = None;
            return Err(io());
        }
        self.writes += 1;
        Ok(())
    }
}
impl SaveFs for MemFs {
    fn list(&self) -> Result<Vec<String>, SaveError> {
        self.live()?;
        Ok(self.files.keys().cloned().collect())
    }
    fn read(&self, name: &str) -> Result<Vec<u8>, SaveError> {
        self.live()?;
        self.files
            .get(name)
            .cloned()
            .ok_or_else(|| std::io::ErrorKind::NotFound.into())
            .map_err(SaveError::Io)
    }
    fn write_atomic(&mut self, name: &str, bytes: &[u8]) -> Result<(), SaveError> {
        self.before()?;
        self.files.insert(name.into(), bytes.to_vec());
        Ok(())
    }
    fn rename(&mut self, from: &str, to: &str) -> Result<(), SaveError> {
        self.before()?;
        if self.files.contains_key(to) {
            return Err(std::io::Error::from(std::io::ErrorKind::AlreadyExists).into());
        }
        let b = self
            .files
            .remove(from)
            .ok_or_else(|| std::io::Error::from(std::io::ErrorKind::NotFound))?;
        self.files.insert(to.into(), b);
        Ok(())
    }
    fn remove(&mut self, name: &str) -> Result<(), SaveError> {
        self.before()?;
        self.files.remove(name);
        Ok(())
    }
}
