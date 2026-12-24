//! 从 `saving` 拆出：卸载区块的写回与延后落盘。

use super::*;

impl Saving {
    /// 失败的快照须完整重试，不能先单独刷出新地形。
    pub fn defer_eviction_flush(&mut self) {
        self.retry_snapshot = true;
    }

    /// 被卸载的改动区块立刻交给存储，之后再读到的是改后的内容。
    pub fn evicted(&self, list: Vec<(ChunkPos, Chunk)>) -> Result<(), SaveError> {
        if list.is_empty() {
            return Ok(());
        }
        self.source.with_store(|s| {
            list.iter().for_each(|(p, c)| s.put(*p, c));
            if self.retry_snapshot {
                return Ok(());
            }
            s.flush()
        })
    }
}
