//! 斜杠命令回执与它的线上编码（`MSR1`）。

use crate::cells;
use anyhow::{bail, ensure, Context, Result};
use mw_world::ChunkPos;

const RECEIPT_MAGIC: &[u8; 4] = b"MSR1";
/// 回执消息最大字节数。
const MAX_RECEIPT_MSG_LEN: usize = 512;

/// 服务端命令执行结果类别。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ServerCommandOutcome {
    /// 已在服务端权威状态生效。
    Applied = 0,
    /// 已通过权限与参数校验，处于受控待交接状态（例如物品库存尚未上线）。
    Deferred = 1,
}

impl ServerCommandOutcome {
    fn from_byte(b: u8) -> Result<Self> {
        match b {
            0 => Ok(Self::Applied),
            1 => Ok(Self::Deferred),
            other => bail!("unknown server command outcome {other}"),
        }
    }
}

/// 服务端执行斜杠命令后返回的幂等回执。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServerCommandReceipt {
    /// 业务结果类别。
    pub outcome: ServerCommandOutcome,
    /// 命令完成时的相关修订号或序号。
    pub revision: u64,
    /// 若改动了区块，携带目标区块坐标便于客户端刷新。
    pub chunk: Option<ChunkPos>,
    /// 面向玩家或日志的简明结果说明。
    pub message: String,
}

impl ServerCommandReceipt {
    /// 编码为带 `MSR1` 魔数的规范小端字节序列。
    pub fn encode(&self) -> Result<Vec<u8>> {
        let msg = self.message.as_bytes();
        ensure!(msg.len() <= MAX_RECEIPT_MSG_LEN, "receipt message too long");
        let mut out = Vec::with_capacity(4 + 1 + 8 + 1 + cells::BYTES + 4 + msg.len());
        out.extend_from_slice(RECEIPT_MAGIC);
        out.push(self.outcome as u8);
        out.extend_from_slice(&self.revision.to_le_bytes());
        match self.chunk {
            Some(c) => {
                out.push(1);
                cells::put(&mut out, [c.x, c.y, c.z]);
            }
            None => out.push(0),
        }
        out.extend_from_slice(&(msg.len() as u32).to_le_bytes());
        out.extend_from_slice(msg);
        Ok(out)
    }

    /// 从规范小端字节序列解码回执并拒绝尾部多余字节。
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        ensure!(bytes.len() >= 18, "truncated server command receipt");
        ensure!(&bytes[0..4] == RECEIPT_MAGIC, "bad server receipt magic");
        let outcome = ServerCommandOutcome::from_byte(bytes[4])?;
        let revision = u64::from_le_bytes(bytes[5..13].try_into()?);
        let (chunk, offset) = match bytes[13] {
            0 => (None, 14usize),
            1 => {
                let ([x, y, z], rest) = cells::split(&bytes[14..])?;
                ensure!(rest.len() >= 4, "truncated server receipt chunk");
                (Some(ChunkPos::new(x, y, z)), 14 + cells::BYTES)
            }
            other => bail!("invalid server receipt chunk flag {other}"),
        };
        let len = u32::from_le_bytes(bytes[offset..offset + 4].try_into()?) as usize;
        ensure!(len <= MAX_RECEIPT_MSG_LEN, "receipt message too large");
        let start = offset + 4;
        let end = start.checked_add(len).context("receipt length overflow")?;
        ensure!(bytes.len() == end, "invalid server receipt length");
        let message = std::str::from_utf8(&bytes[start..end])
            .context("invalid receipt utf8")?
            .to_owned();
        Ok(Self {
            outcome,
            revision,
            chunk,
            message,
        })
    }
}
