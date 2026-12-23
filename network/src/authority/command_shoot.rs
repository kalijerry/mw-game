//! 射箭命令的规范小端编码：标签 30，方向 3 个 `i32` 加拉弦时长 `u32`。

use super::command::AuthorityCommand;
use anyhow::{ensure, Result};

pub(super) const TAG: u8 = 30;

pub(super) fn encode(dir: &[i32; 3], held_ms: u32) -> Vec<u8> {
    let mut out = vec![TAG];
    for v in dir {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&held_ms.to_le_bytes());
    out
}

pub(super) fn decode(input: &[u8]) -> Result<AuthorityCommand> {
    ensure!(input.len() == 16, "bad shoot command length");
    let word = |i: usize| <[u8; 4]>::try_from(&input[i * 4..i * 4 + 4]);
    Ok(AuthorityCommand::Shoot {
        dir: [
            i32::from_le_bytes(word(0)?),
            i32::from_le_bytes(word(1)?),
            i32::from_le_bytes(word(2)?),
        ],
        held_ms: u32::from_le_bytes(word(3)?),
    })
}
