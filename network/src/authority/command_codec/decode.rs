//! 从 `command_codec` 拆出：`decode`。

use super::*;

impl AuthorityCommand {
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
            CHAIN_TAG => {
                let (pos, input) = cells::split(input)?;
                ensure!(input.len() == 9, "bad chain break command length");
                Ok(Self::BreakChain {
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
            super::super::command_craft::fill::TAG => {
                super::super::command_craft::fill::decode(input)
            }
            super::super::command_craft::chain::TAG => {
                super::super::command_craft::chain::decode(input)
            }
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
            super::super::gun_query::order::TAG => super::super::gun_query::order::decode(input),
            super::super::exec_inv::pick::TAG => super::super::exec_inv::pick::decode(input),
            super::super::command_deck::TAG => super::super::command_deck::decode(input),
            super::super::command_shoot::TAG => super::super::command_shoot::decode(input),
            super::super::command_enchant::TAG => {
                super::super::command_enchant_codec::decode(input).map(Self::Enchant)
            }
            23 => super::super::circuit_chip::decode_command(input),
            27 => super::super::area::decode_command(input),
            super::super::area::paste::TAG => super::super::area::paste::decode_command(input),
            26 => Self::decode_village(input),
            other => bail!("unknown authority command tag {other}"),
        }
    }
}
