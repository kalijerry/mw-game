//! `AuthorityCommand::FillGrid` 的规范小端编解码与参数边界校验。
//!
//! 载荷格式（不含标签字节 `TAG = 31`）：
//! `dim: u8` · `mode: u8` · `id_len: u16` · `recipe_id: [u8; id_len]` ·
//! `box_count: u8` · `box_count × cells::BYTES`（每个候选容器 `[Coord; 3]`）。

use crate::authority::command::{AuthorityCommand, MAX_CMD_LEN};
use crate::cells;
use anyhow::{bail, ensure, Context, Result};
use mw_items::fill_plan::FillMode;
use mw_mod_containers::fill_pull::MAX_FILL_CONTAINERS;

/// 原子配方填料命令的协议标签。
pub(crate) const TAG: u8 = 31;

/// 配方标识最大字节数，防止恶意超长载荷。
const MAX_RECIPE_ID_BYTES: usize = 128;

/// 将 [`AuthorityCommand::FillGrid`] 编码为规范小端字节。
pub(crate) fn encode(cmd: &AuthorityCommand) -> Result<Vec<u8>> {
    let AuthorityCommand::FillGrid {
        recipe_id,
        dim,
        mode,
        containers,
    } = cmd
    else {
        bail!("not a fill grid command");
    };
    ensure!(matches!(*dim, 2 | 3), "bad fill grid dim");
    ensure!(FillMode::from_code(*mode).is_some(), "bad fill grid mode");
    let bytes = recipe_id.as_bytes();
    ensure!(
        !bytes.is_empty()
            && bytes.len() <= MAX_RECIPE_ID_BYTES
            && !recipe_id.chars().any(char::is_whitespace),
        "bad fill grid recipe id"
    );
    ensure!(
        containers.len() <= MAX_FILL_CONTAINERS,
        "too many fill grid containers"
    );
    let len = u16::try_from(bytes.len()).context("recipe id too long")?;
    let mut out = Vec::with_capacity(1 + 2 + 2 + bytes.len() + 1 + containers.len() * cells::BYTES);
    out.push(TAG);
    out.push(*dim);
    out.push(*mode);
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(bytes);
    out.push(containers.len() as u8);
    for &pos in containers {
        cells::put(&mut out, pos);
    }
    ensure!(out.len() <= MAX_CMD_LEN, "fill grid command too large");
    Ok(out)
}

/// 解码标签 `TAG` 之后的载荷字节，拒绝截断、非法字段与尾部多余字节。
pub(crate) fn decode(input: &[u8]) -> Result<AuthorityCommand> {
    ensure!(input.len() >= 5, "truncated fill grid command");
    let dim = input[0];
    let mode = input[1];
    ensure!(matches!(dim, 2 | 3), "bad fill grid dim");
    ensure!(FillMode::from_code(mode).is_some(), "bad fill grid mode");
    let id_len = u16::from_le_bytes(input[2..4].try_into()?) as usize;
    ensure!(
        id_len > 0 && id_len <= MAX_RECIPE_ID_BYTES && input.len() > 4 + id_len,
        "bad fill grid recipe id length"
    );
    let recipe_id = std::str::from_utf8(&input[4..4 + id_len])
        .context("invalid fill grid recipe id utf8")?
        .to_owned();
    ensure!(
        !recipe_id.chars().any(char::is_whitespace),
        "bad fill grid recipe id"
    );
    let rest = &input[4 + id_len..];
    let count = rest[0] as usize;
    ensure!(
        count <= MAX_FILL_CONTAINERS,
        "too many fill grid containers"
    );
    let mut cur = &rest[1..];
    ensure!(
        cur.len() == count * cells::BYTES,
        "bad fill grid containers length"
    );
    let mut containers = Vec::with_capacity(count);
    for _ in 0..count {
        let (pos, tail) = cells::split(cur)?;
        containers.push(pos);
        cur = tail;
    }
    Ok(AuthorityCommand::FillGrid {
        recipe_id,
        dim,
        mode,
        containers,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fill_grid_command_roundtrips_and_rejects_malformed_inputs() {
        let cmd = AuthorityCommand::FillGrid {
            recipe_id: "base:workbench".into(),
            dim: 3,
            mode: FillMode::MaxBatch.code(),
            containers: vec![[1, 64, -2], [3, 64, 5]],
        };
        let bytes = cmd.encode().unwrap();
        assert_eq!(bytes[0], TAG);
        assert_eq!(AuthorityCommand::decode(&bytes).unwrap(), cmd);

        // 尾部多余字节拒绝
        let mut trailing = bytes.clone();
        trailing.push(0);
        assert!(AuthorityCommand::decode(&trailing).is_err());

        // 非法边长、模式、空标识、超容器上限均拒绝
        for bad in [
            AuthorityCommand::FillGrid {
                recipe_id: "r".into(),
                dim: 4,
                mode: 0,
                containers: vec![],
            },
            AuthorityCommand::FillGrid {
                recipe_id: "r".into(),
                dim: 2,
                mode: 9,
                containers: vec![],
            },
            AuthorityCommand::FillGrid {
                recipe_id: String::new(),
                dim: 2,
                mode: 0,
                containers: vec![],
            },
            AuthorityCommand::FillGrid {
                recipe_id: "r".into(),
                dim: 3,
                mode: 0,
                containers: vec![[0, 0, 0]; MAX_FILL_CONTAINERS + 1],
            },
        ] {
            assert!(bad.encode().is_err());
        }
    }
}
