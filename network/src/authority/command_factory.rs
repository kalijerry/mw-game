//! 工厂窗口命令（标签 18）的规范小端编码。
//!
//! | 标签 | 内容 |
//! | --- | --- |
//! | 18 | `u8` 种类 · 3×`Coord` 机器坐标 · `u64` 预期工厂修订 · `u32` 件数 · `u16` 物品名长度 · 物品名 |
//!
//! 放入、加燃料、取走、取回的种类字节可带 [`mw_mod_factory::HAND`]：物品走鼠标上那堆而不是背包。

use super::command::{AuthorityCommand, MAX_CMD_LEN};
use crate::cells;
use anyhow::{bail, ensure, Context, Result};

/// 物品名长度上限，与稳定名称的实际长度相比绰绰有余。
const MAX_NAME: usize = 64;
// 标签、种类、坐标、修订、件数和文本长度都计入整条命令。
const HEADER: usize = 2 + cells::BYTES + size_of::<u64>() + size_of::<u32>() + size_of::<u16>();
const MAX_SETTING: usize = MAX_CMD_LEN - HEADER;

fn max_item(kind: u8) -> usize {
    if kind == mw_mod_factory::Kind::Configure.code() {
        MAX_SETTING
    } else {
        MAX_NAME
    }
}

impl AuthorityCommand {
    /// 检查包含前缀的完整工厂配置，供窗口在排入同批操作前使用。
    pub fn check_factory_setting(setting: &str) -> Result<()> {
        ensure!(!setting.is_empty(), "工厂配置不能为空");
        ensure!(
            setting.len() <= MAX_SETTING,
            "工厂配置含前缀共 {} 字节，最多 {MAX_SETTING} 字节",
            setting.len()
        );
        Ok(())
    }

    /// 只在工厂窗口命令上调用：编码为带标签的载荷。
    pub(super) fn encode_factory(&self) -> Result<Vec<u8>> {
        let Self::Factory {
            pos,
            kind,
            item,
            count,
            expect_rev,
        } = self
        else {
            bail!("not a factory command");
        };
        if *kind == mw_mod_factory::Kind::Configure.code() {
            Self::check_factory_setting(item)?;
        } else {
            ensure!(
                !item.is_empty() && item.len() <= MAX_NAME,
                "bad factory item name"
            );
        }
        let mut out = vec![18, *kind];
        cells::put(&mut out, *pos);
        out.extend_from_slice(&expect_rev.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
        out.extend_from_slice(&(item.len() as u16).to_le_bytes());
        out.extend_from_slice(item.as_bytes());
        Ok(out)
    }

    /// 解码标签 18 的载荷（不含标签），拒绝长度不符、未知种类与空件数。
    pub(super) fn decode_factory(input: &[u8]) -> Result<Self> {
        let (&kind, rest) = input.split_first().context("truncated factory command")?;
        ensure!(
            mw_mod_factory::Kind::from_wire(kind).is_some(),
            "unknown factory kind"
        );
        let (pos, rest) = cells::split(rest)?;
        ensure!(rest.len() >= 8 + 4 + 2, "truncated factory command");
        let expect_rev = u64::from_le_bytes(rest[..8].try_into()?);
        let count = u32::from_le_bytes(rest[8..12].try_into()?);
        ensure!(count > 0, "empty factory count");
        let len = usize::from(u16::from_le_bytes(rest[12..14].try_into()?));
        ensure!(
            len > 0 && len <= max_item(kind) && rest.len() == 14 + len,
            "bad factory item length"
        );
        let item = String::from_utf8(rest[14..].to_vec())?;
        Ok(Self::Factory {
            pos,
            kind,
            item,
            count,
            expect_rev,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_mod_factory::Kind;

    fn cmd(kind: Kind, item: String) -> AuthorityCommand {
        AuthorityCommand::Factory {
            pos: [5_000_000_000, -5_000_000_000, 3],
            kind: kind.code(),
            item,
            count: 1,
            expect_rev: u64::MAX,
        }
    }

    #[test]
    fn setting_budget_includes_prefix_and_full_command_header() {
        let mut setting = format!("ctl:program:{}", "矿".repeat(1348));
        assert_eq!(setting.len(), 4056);
        let command = cmd(Kind::Configure, setting.clone());
        let mut bytes = command.encode().unwrap();
        assert_eq!(bytes.len(), 4096);
        assert_eq!(&bytes[38..40], &4056u16.to_le_bytes());
        assert_eq!(&bytes[40..], setting.as_bytes());
        assert_eq!(AuthorityCommand::decode(&bytes).unwrap(), command);

        setting.push('x');
        let over = cmd(Kind::Configure, setting);
        let error = over.encode().unwrap_err().to_string();
        assert!(error.contains("4057") && error.contains("4056"));

        // 模拟旧编码器给出的完整超限载荷，长度字段本身正确。
        bytes[38..40].copy_from_slice(&4057u16.to_le_bytes());
        bytes.push(b'x');
        assert!(AuthorityCommand::decode(&bytes).is_err());
        assert!(AuthorityCommand::decode_factory(&bytes[1..]).is_err());
    }

    #[test]
    fn ordinary_names_keep_their_own_limit() {
        let command = cmd(Kind::Choose, "x".repeat(64));
        let mut bytes = command.encode().unwrap();
        assert_eq!(AuthorityCommand::decode(&bytes).unwrap(), command);
        assert!(cmd(Kind::Choose, "x".repeat(65)).encode().is_err());
        bytes[38..40].copy_from_slice(&65u16.to_le_bytes());
        bytes.push(b'x');
        assert!(AuthorityCommand::decode(&bytes).is_err());
        assert!(cmd(Kind::Configure, String::new()).encode().is_err());
    }
}
