//! 权威命令的规范小端编码与解码；枚举定义与回执见 `command.rs`。

mod actor;

use super::command::{AuthorityCommand, LOOK_NONE, MAX_CMD_LEN};
use crate::cells;
use actor::{actor_cmd, decode_actor};
use anyhow::{bail, ensure, Context, Result};
mod decode;

/// 连锁挖掘的命令编号。
const CHAIN_TAG: u8 = 34;

impl AuthorityCommand {
    /// 编码为规范小端载荷字节。
    pub fn encode(&self) -> Result<Vec<u8>> {
        match self {
            Self::Inv {
                kind,
                slot,
                slot2,
                button,
                expect_rev,
            } => {
                let mut out = vec![5, *kind];
                out.extend_from_slice(&slot.to_le_bytes());
                out.extend_from_slice(&slot2.to_le_bytes());
                out.push(*button);
                out.extend_from_slice(&expect_rev.to_le_bytes());
                Ok(out)
            }
            Self::Break {
                pos,
                face,
                expect_chunk_rev,
            } => {
                let mut out = vec![2];
                cells::put(&mut out, *pos);
                out.push(*face);
                out.extend_from_slice(&expect_chunk_rev.to_le_bytes());
                Ok(out)
            }
            Self::BreakChain {
                pos,
                face,
                expect_chunk_rev,
            } => {
                let mut out = vec![CHAIN_TAG];
                cells::put(&mut out, *pos);
                out.push(*face);
                out.extend_from_slice(&expect_chunk_rev.to_le_bytes());
                Ok(out)
            }
            Self::Use {
                pos,
                face,
                hand,
                look,
                expect_chunk_rev,
            } => {
                let mut out = vec![3];
                cells::put(&mut out, *pos);
                out.extend_from_slice(&[*face, *hand]);
                out.extend_from_slice(&expect_chunk_rev.to_le_bytes());
                // 不带环境时仍是旧的 22 字节；带环境才在末尾追加一个字节。
                if *look != LOOK_NONE {
                    out.push(*look);
                }
                Ok(out)
            }
            Self::Pickup {
                drop_id,
                expect_drop_rev,
            } => {
                let mut out = vec![4];
                out.extend_from_slice(&drop_id.to_le_bytes());
                out.extend_from_slice(&expect_drop_rev.to_le_bytes());
                Ok(out)
            }
            Self::Container {
                pos,
                kind,
                slot,
                count,
                expect_rev,
            } => {
                let mut out = vec![6];
                cells::put(&mut out, *pos);
                out.push(*kind);
                out.extend_from_slice(&slot.to_le_bytes());
                out.extend_from_slice(&count.to_le_bytes());
                out.extend_from_slice(&expect_rev.to_le_bytes());
                Ok(out)
            }
            Self::Attack {
                actor_id,
                seen,
                at_ms,
            } => {
                let mut out = actor_cmd(7, *actor_id)?;
                out.extend_from_slice(&at_ms.to_le_bytes());
                if let Some(seen) = seen {
                    cells::put(&mut out, *seen);
                }
                Ok(out)
            }
            Self::Boat { op, id, pos_mm } => {
                let mut out = vec![21, *op];
                out.extend_from_slice(&id.to_le_bytes());
                cells::put(&mut out, *pos_mm);
                Ok(out)
            }
            Self::Village { .. } => self.encode_village(),
            Self::Vehicle { op, id, pos } => {
                let mut out = vec![24, *op];
                out.extend_from_slice(&id.to_le_bytes());
                cells::put(&mut out, *pos);
                Ok(out)
            }
            Self::Gun(order) => Ok(super::gun_query::order::encode(order)),
            Self::Deck(edit) => Ok(super::command_deck::encode(edit)),
            Self::Shoot { dir, held_ms } => Ok(super::command_shoot::encode(dir, *held_ms)),
            Self::Enchant(cmd) => super::command_enchant_codec::encode(cmd),
            Self::FeedHound { actor_id } => actor_cmd(9, *actor_id),
            Self::TendAnimal { actor_id } => actor_cmd(28, *actor_id),
            Self::Eat { .. } | Self::Door { .. } | Self::Sleep { .. } | Self::Respawn => {
                Ok(self.encode_life())
            }
            Self::Craft { .. } | Self::GridClear | Self::Throw { .. } | Self::Palette { .. } => {
                Ok(self.encode_craft())
            }
            Self::PickBlock {
                pos,
                with_data,
                slot,
            } => Ok(super::exec_inv::pick::encode(*pos, *with_data, *slot)),
            Self::FillGrid { .. } => super::command_craft::fill::encode(self),
            Self::ChainCraft { .. } => super::command_craft::chain::encode(self),
            Self::Interact { pos } => {
                let mut out = vec![8];
                cells::put(&mut out, *pos);
                Ok(out)
            }
            Self::PasteBlocks { cells } => super::area::paste::encode_command(cells),
            Self::Area { corners, sneak } => Ok(super::area::encode_command(corners, *sneak)),
            Self::Chip { pos, from } => Ok(super::circuit_chip::encode_command(pos, from)),
            Self::Factory { .. } => self.encode_factory(),
            Self::Vault { pos, op } => {
                let mut out = vec![20];
                cells::put(&mut out, *pos);
                out.extend(op.encode());
                Ok(out)
            }
            Self::Crew { post, order } => {
                let mut out = vec![22];
                cells::put(&mut out, *post);
                out.extend(order.encode());
                Ok(out)
            }
            Self::Intent { .. } => self.encode_intent(),
            Self::PlaceBlock { pos, block } => {
                ensure!(!block.is_empty(), "empty block name");
                let bytes = block.as_bytes();
                let len = u16::try_from(bytes.len()).context("block name too long")?;
                let mut out = Vec::with_capacity(1 + cells::BYTES + 2 + bytes.len());
                out.push(1);
                cells::put(&mut out, *pos);
                out.extend_from_slice(&len.to_le_bytes());
                out.extend_from_slice(bytes);
                ensure!(out.len() <= MAX_CMD_LEN, "command too large");
                Ok(out)
            }
        }
    }
}
