//! 生命类命令的规范小端编码：进食（7）、开门（8）、睡觉（9），均为定长。
//!
//! | 标签 | 内容 |
//! | --- | --- |
//! | 7 | `u16` 背包格号 |
//! | 8 | 下半格 3 个 `i32` · `u64` 预期区块修订（0 不核对） |
//! | 9 | 床的 3 个 `i32` |

use super::command::AuthorityCommand;
use super::command_codec::{put_pos, read_pos};
use anyhow::{bail, ensure, Result};

impl AuthorityCommand {
    /// 只在生命类命令上调用：编码为带标签的定长载荷。
    pub(super) fn encode_life(&self) -> Vec<u8> {
        match self {
            Self::Eat { slot } => {
                let mut out = vec![7];
                out.extend_from_slice(&slot.to_le_bytes());
                out
            }
            Self::Door {
                lower,
                expect_chunk_rev,
            } => {
                let mut out = vec![8];
                put_pos(&mut out, lower);
                out.extend_from_slice(&expect_chunk_rev.to_le_bytes());
                out
            }
            Self::Sleep { bed } => {
                let mut out = vec![9];
                put_pos(&mut out, bed);
                out
            }
            _ => Vec::new(),
        }
    }

    /// 解码标签 7 至 9 的载荷（不含标签），拒绝长度不符。
    pub(super) fn decode_life(tag: u8, input: &[u8]) -> Result<Self> {
        match tag {
            7 => {
                ensure!(input.len() == 2, "bad eat command length");
                Ok(Self::Eat {
                    slot: u16::from_le_bytes(input.try_into()?),
                })
            }
            8 => {
                ensure!(input.len() == 20, "bad door command length");
                Ok(Self::Door {
                    lower: read_pos(input)?,
                    expect_chunk_rev: u64::from_le_bytes(input[12..20].try_into()?),
                })
            }
            9 => {
                ensure!(input.len() == 12, "bad sleep command length");
                Ok(Self::Sleep {
                    bed: read_pos(input)?,
                })
            }
            other => bail!("unknown life command tag {other}"),
        }
    }
}
