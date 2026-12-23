//! `AuthorityCommand::ChainCraft` 的规范小端编解码与参数边界校验。
//!
//! 载荷格式（不含标签字节 `TAG = 32`）：
//! `dim: u8` · `reuse_held: u8` · `step_count: u8` ·
//! `step_count × (id_len: u16 · recipe_id: [u8; id_len] · runs: u32)` ·
//! `box_count: u8` · `box_count × cells::BYTES`。

use crate::authority::command::{AuthorityCommand, MAX_CMD_LEN};
use crate::cells;
use anyhow::{bail, ensure, Context, Result};
use mw_items::craft_plan::{
    MAX_CHAIN_CONTAINERS, MAX_CHAIN_STEPS, MAX_RECIPE_ID_BYTES, MAX_TOTAL_RUNS,
};

/// 原子连锁合成命令的协议标签。
pub(crate) const TAG: u8 = 32;

/// 将 [`AuthorityCommand::ChainCraft`] 编码为规范小端字节。
pub(crate) fn encode(cmd: &AuthorityCommand) -> Result<Vec<u8>> {
    let AuthorityCommand::ChainCraft {
        dim,
        steps,
        containers,
        reuse_held,
    } = cmd
    else {
        bail!("not a chain craft command");
    };
    ensure!(matches!(*dim, 2 | 3), "bad chain craft dim");
    ensure!(
        !steps.is_empty() && steps.len() <= MAX_CHAIN_STEPS,
        "bad chain craft step count"
    );
    ensure!(
        containers.len() <= MAX_CHAIN_CONTAINERS,
        "too many chain craft containers"
    );
    let mut out = vec![TAG, *dim, u8::from(*reuse_held), steps.len() as u8];
    let mut total_runs: u64 = 0;
    for (recipe_id, runs) in steps {
        let bytes = recipe_id.as_bytes();
        ensure!(
            !bytes.is_empty()
                && bytes.len() <= MAX_RECIPE_ID_BYTES
                && !recipe_id.chars().any(char::is_whitespace)
                && *runs > 0,
            "bad chain craft step"
        );
        total_runs = total_runs.saturating_add(u64::from(*runs));
        let len = u16::try_from(bytes.len()).context("recipe id too long")?;
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(bytes);
        out.extend_from_slice(&runs.to_le_bytes());
    }
    ensure!(
        total_runs <= u64::from(MAX_TOTAL_RUNS),
        "too many chain craft runs"
    );
    out.push(containers.len() as u8);
    for &pos in containers {
        cells::put(&mut out, pos);
    }
    ensure!(out.len() <= MAX_CMD_LEN, "chain craft command too large");
    Ok(out)
}

/// 解码标签 `TAG` 之后的载荷字节，拒绝截断、越界、非法配方键与尾部多余字节。
pub(crate) fn decode(input: &[u8]) -> Result<AuthorityCommand> {
    ensure!(input.len() >= 4, "truncated chain craft command");
    let dim = input[0];
    let reuse_flag = input[1];
    let step_count = input[2] as usize;
    ensure!(matches!(dim, 2 | 3), "bad chain craft dim");
    ensure!(reuse_flag <= 1, "bad chain craft reuse_held flag");
    ensure!(
        step_count > 0 && step_count <= MAX_CHAIN_STEPS,
        "bad chain craft step count"
    );
    let mut cur = &input[3..];
    let mut steps = Vec::with_capacity(step_count);
    let mut total_runs: u64 = 0;
    for _ in 0..step_count {
        ensure!(cur.len() >= 2, "truncated chain craft step id_len");
        let id_len = u16::from_le_bytes(cur[0..2].try_into()?) as usize;
        ensure!(
            id_len > 0 && id_len <= MAX_RECIPE_ID_BYTES && cur.len() >= 2 + id_len + 4,
            "bad chain craft recipe id length"
        );
        let recipe_id = std::str::from_utf8(&cur[2..2 + id_len])
            .context("invalid chain craft recipe id utf8")?
            .to_owned();
        ensure!(
            !recipe_id.chars().any(char::is_whitespace),
            "bad chain craft recipe id"
        );
        let runs = u32::from_le_bytes(cur[2 + id_len..6 + id_len].try_into()?);
        ensure!(runs > 0, "zero chain craft runs");
        total_runs = total_runs.saturating_add(u64::from(runs));
        steps.push((recipe_id, runs));
        cur = &cur[6 + id_len..];
    }
    ensure!(
        total_runs <= u64::from(MAX_TOTAL_RUNS),
        "too many chain craft runs"
    );
    ensure!(!cur.is_empty(), "truncated chain craft containers");
    let box_count = cur[0] as usize;
    ensure!(
        box_count <= MAX_CHAIN_CONTAINERS,
        "too many chain craft containers"
    );
    cur = &cur[1..];
    ensure!(
        cur.len() == box_count * cells::BYTES,
        "bad chain craft containers length"
    );
    let mut containers = Vec::with_capacity(box_count);
    for _ in 0..box_count {
        let (pos, tail) = cells::split(cur)?;
        containers.push(pos);
        cur = tail;
    }
    Ok(AuthorityCommand::ChainCraft {
        dim,
        steps,
        containers,
        reuse_held: reuse_flag == 1,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chain_craft_command_roundtrips_and_rejects_invalid_packets() {
        let cmd = AuthorityCommand::ChainCraft {
            dim: 3,
            steps: vec![("plank".into(), 2), ("stick".into(), 1)],
            containers: vec![[1, 64, -2], [3, 64, 5]],
            reuse_held: true,
        };
        let bytes = cmd.encode().unwrap();
        assert_eq!(bytes[0], TAG);
        assert_eq!(AuthorityCommand::decode(&bytes).unwrap(), cmd);

        let mut trailing = bytes.clone();
        trailing.push(0);
        assert!(AuthorityCommand::decode(&trailing).is_err());

        let too_many = AuthorityCommand::ChainCraft {
            dim: 3,
            steps: vec![("r".into(), 1); MAX_CHAIN_STEPS + 1],
            containers: vec![],
            reuse_held: true,
        };
        assert!(too_many.encode().is_err());
    }
}
