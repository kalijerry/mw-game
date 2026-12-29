//! 从 `cmd` 拆出：`into_authority`。

use super::*;

impl SessionCmd {
    pub(crate) fn into_authority(self) -> AuthorityCommand {
        match self {
            Self::PlaceBlock { pos, block } => AuthorityCommand::PlaceBlock { pos, block },
            // 命中面服务端不用于挖掘，这里固定取顶面；区块修订 0 表示不核对。
            Self::BreakBlock { pos } => AuthorityCommand::Break {
                pos,
                face: 2,
                expect_chunk_rev: 0,
            },
            Self::BreakChain { pos } => AuthorityCommand::BreakChain {
                pos,
                face: 2,
                expect_chunk_rev: 0,
            },
            Self::Pickup { drop_id } => AuthorityCommand::Pickup {
                drop_id,
                expect_drop_rev: 0,
            },
            // 出手时刻在 `WorkerMsg::SendCmd` 里，转换后填上。
            Self::Attack { actor_id, seen } => AuthorityCommand::Attack {
                actor_id,
                seen,
                at_ms: 0,
            },
            Self::Shoot { dir, held_ms } => AuthorityCommand::Shoot { dir, held_ms },
            Self::Boat { op, id, pos_mm } => AuthorityCommand::Boat { op, id, pos_mm },
            Self::Vehicle { op, id, pos } => AuthorityCommand::Vehicle { op, id, pos },
            Self::Gun(order) => AuthorityCommand::Gun(order),
            Self::Deck(edit) => AuthorityCommand::Deck(edit),
            Self::Crew { post, order } => AuthorityCommand::Crew { post, order },
            Self::Village {
                op,
                id,
                pos_mm,
                offer,
            } => AuthorityCommand::Village {
                op,
                id,
                pos_mm,
                offer,
            },
            Self::Interact { pos } => AuthorityCommand::Interact { pos },
            Self::Chip { pos, from } => AuthorityCommand::Chip { pos, from },
            Self::Area(corners, sneak) => AuthorityCommand::Area { corners, sneak },
            Self::PasteBlocks(cells) => AuthorityCommand::PasteBlocks { cells },
            Self::FeedHound { actor_id } => AuthorityCommand::FeedHound { actor_id },
            Self::TendAnimal { actor_id } => AuthorityCommand::TendAnimal { actor_id },
            Self::Inv {
                kind,
                slot,
                slot2,
                button,
                expect_rev,
            } => AuthorityCommand::Inv {
                kind,
                slot,
                slot2,
                button,
                expect_rev,
            },
            Self::Vault { pos, op } => AuthorityCommand::Vault { pos, op },
            Self::Factory {
                pos,
                kind,
                item,
                count,
                expect_rev,
            } => AuthorityCommand::Factory {
                pos,
                kind,
                item,
                count,
                expect_rev,
            },
            Self::Intent { system, verb, arg } => AuthorityCommand::Intent { system, verb, arg },
            life @ (Self::Eat { .. } | Self::Door { .. } | Self::Sleep { .. } | Self::Respawn) => {
                life.life_authority()
            }
            craft @ (Self::Craft { .. }
            | Self::FillGrid { .. }
            | Self::ChainCraft(_)
            | Self::GridClear
            | Self::Container { .. }
            | Self::Enchant(_)
            | Self::Throw { .. }
            | Self::Palette { .. }
            | Self::PickBlock { .. }
            | Self::UseBlock { .. }) => craft.craft_authority(),
        }
    }
}
