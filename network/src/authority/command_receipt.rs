//! 命令回执及其定长字节格式。

use crate::cells;
use anyhow::{Context, Result};
use mw_world::ChunkPos;

/// 实时权威服务端提交命令后返回的幂等回执。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CommandReceipt {
    /// 命令作用的目标区块坐标。
    pub chunk: ChunkPos,
    /// 命令生效时的地形系统修订号。
    pub revision: u64,
    /// 命令生效后的累计放置次数。
    pub placements: u64,
}

impl CommandReceipt {
    /// 编码后的字节数。
    pub(crate) const BYTES: usize = cells::BYTES + 16;

    /// 编码为 规范小端序列，长 [`CommandReceipt::BYTES`]。
    pub fn encode(self) -> [u8; Self::BYTES] {
        let mut out = [0u8; Self::BYTES];
        let (chunk, counts) = out.split_at_mut(cells::BYTES);
        let ChunkPos { x, y, z } = self.chunk;
        chunk.copy_from_slice(&cells::bytes([x, y, z]));
        counts[..8].copy_from_slice(&self.revision.to_le_bytes());
        counts[8..].copy_from_slice(&self.placements.to_le_bytes());
        out
    }

    /// 从定长小端序列解码回执。
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        let ([x, y, z], counts) = cells::split(bytes)?;
        let counts: &[u8; 16] = counts
            .try_into()
            .context("invalid command receipt length")?;
        let chunk = ChunkPos::new(x, y, z);
        let revision = u64::from_le_bytes(counts[..8].try_into()?);
        let placements = u64::from_le_bytes(counts[8..].try_into()?);
        Ok(Self {
            chunk,
            revision,
            placements,
        })
    }
}
