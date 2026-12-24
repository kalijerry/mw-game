//! 权威命令的规范小端编码与解码；枚举定义与回执见 `command.rs`。

use super::command::{AuthorityCommand, LOOK_NONE, MAX_CMD_LEN};
use crate::cells;
use anyhow::{bail, ensure, Context, Result};

fn actor_cmd(tag: u8, actor_id: u64) -> Result<Vec<u8>> {
    let mut out = Vec::with_capacity(9);
    out.push(tag);
    out.extend_from_slice(&actor_id.to_le_bytes());
    Ok(out)
}

fn decode_actor(tag: u8, input: &[u8]) -> Result<AuthorityCommand> {
    ensure!(input.len() == 8, "bad actor command length");
    let actor_id = u64::from_le_bytes(input.try_into()?);
    Ok(match tag {
        7 => AuthorityCommand::Attack { actor_id },
        9 => AuthorityCommand::FeedHound { actor_id },
        _ => AuthorityCommand::TendAnimal { actor_id },
    })
}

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
            Self::Attack { actor_id } => actor_cmd(7, *actor_id),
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

    /// 从规范小端载荷解码命令并拒绝尾部多余字节。
    pub fn decode(mut input: &[u8]) -> Result<Self> {
        ensure!(
            !input.is_empty() && input.len() <= MAX_CMD_LEN,
            "bad command"
        );
        let tag = input[0];
        input = &input[1..];
        match tag {
            1 => {
                let (pos, input) = cells::split(input)?;
                ensure!(input.len() >= 2, "truncated place command");
                let len = u16::from_le_bytes(input[0..2].try_into()?) as usize;
                let input = &input[2..];
                ensure!(input.len() == len, "bad block name length");
                let block = std::str::from_utf8(input)
                    .context("invalid block utf8")?
                    .to_owned();
                ensure!(
                    !block.is_empty() && !block.chars().any(char::is_whitespace),
                    "bad block name"
                );
                Ok(Self::PlaceBlock { pos, block })
            }
            2 => {
                let (pos, input) = cells::split(input)?;
                ensure!(input.len() == 9, "bad break command length");
                Ok(Self::Break {
                    pos,
                    face: input[0],
                    expect_chunk_rev: u64::from_le_bytes(input[1..9].try_into()?),
                })
            }
            3 => {
                let (pos, input) = cells::split(input)?;
                ensure!(matches!(input.len(), 10 | 11), "bad use command length");
                // 末尾多出的一个字节是放置环境；写成“不带环境”的值属于非规范编码，拒绝。
                let look = input.get(10).copied().unwrap_or(LOOK_NONE);
                ensure!(
                    input.len() == 10 || look != LOOK_NONE,
                    "non-canonical use command"
                );
                Ok(Self::Use {
                    pos,
                    face: input[0],
                    hand: input[1],
                    look,
                    expect_chunk_rev: u64::from_le_bytes(input[2..10].try_into()?),
                })
            }
            4 => {
                ensure!(input.len() == 16, "bad pickup command length");
                Ok(Self::Pickup {
                    drop_id: u64::from_le_bytes(input[0..8].try_into()?),
                    expect_drop_rev: u64::from_le_bytes(input[8..16].try_into()?),
                })
            }
            5 => {
                ensure!(input.len() == 14, "bad inventory command length");
                Ok(Self::Inv {
                    kind: input[0],
                    slot: u16::from_le_bytes(input[1..3].try_into()?),
                    slot2: u16::from_le_bytes(input[3..5].try_into()?),
                    button: input[5],
                    expect_rev: u64::from_le_bytes(input[6..14].try_into()?),
                })
            }
            6 => {
                let (pos, input) = cells::split(input)?;
                ensure!(input.len() == 15, "bad container command length");
                Ok(Self::Container {
                    pos,
                    kind: input[0],
                    slot: u16::from_le_bytes(input[1..3].try_into()?),
                    count: u32::from_le_bytes(input[3..7].try_into()?),
                    expect_rev: u64::from_le_bytes(input[7..15].try_into()?),
                })
            }
            7 | 9 | 28 => decode_actor(tag, input),
            8 => Ok(Self::Interact {
                pos: cells::only(input)?,
            }),
            10..=12 | 17 => Self::decode_life(tag, input),
            13..=16 => Self::decode_craft(tag, input),
            super::command_craft::fill::TAG => super::command_craft::fill::decode(input),
            super::command_craft::chain::TAG => super::command_craft::chain::decode(input),
            18 => Self::decode_factory(input),
            19 => Self::decode_intent(input),
            20 => {
                let (pos, op) = cells::split(input)?;
                ensure!(!op.is_empty(), "truncated vault command");
                Ok(Self::Vault {
                    pos,
                    op: mw_vault_host::VaultOp::decode(op).map_err(anyhow::Error::msg)?,
                })
            }
            21 => {
                ensure!(
                    input.len() == 9 + cells::BYTES && input[0] <= 5,
                    "bad boat command"
                );
                Ok(Self::Boat {
                    op: input[0],
                    id: u64::from_le_bytes(input[1..9].try_into()?),
                    pos_mm: cells::only(&input[9..])?,
                })
            }
            22 => {
                let (post, order) = cells::split(input)?;
                ensure!(!order.is_empty(), "truncated crew command");
                Ok(Self::Crew {
                    post,
                    order: mw_crew::Order::decode(order).map_err(anyhow::Error::msg)?,
                })
            }
            24 => {
                ensure!(input.len() > 5 && input[0] <= 4, "bad vehicle command");
                Ok(Self::Vehicle {
                    op: input[0],
                    id: u32::from_le_bytes(input[1..5].try_into()?),
                    pos: cells::only(&input[5..])?,
                })
            }
            super::command_deck::TAG => super::command_deck::decode(input),
            super::command_shoot::TAG => super::command_shoot::decode(input),
            super::command_enchant::TAG => {
                super::command_enchant_codec::decode(input).map(Self::Enchant)
            }
            23 => super::circuit_chip::decode_command(input),
            27 => super::area::decode_command(input),
            super::area::paste::TAG => super::area::paste::decode_command(input),
            26 => Self::decode_village(input),
            other => bail!("unknown authority command tag {other}"),
        }
    }
}
