//! 游戏层的命令换成会话命令。

use mw_net::SessionCmd;
use mw_play::RemoteCmd;

/// 游戏层排出的一条联机命令。
pub fn session_cmd(cmd: RemoteCmd) -> SessionCmd {
    match cmd {
        RemoteCmd::Casting { text, pour } => SessionCmd::Intent {
            system: "casting".into(),
            verb: if pour { "pour" } else { "set" }.into(),
            arg: text,
        },
        RemoteCmd::Pickup { drop_id } => SessionCmd::Pickup { drop_id },
        RemoteCmd::Enchant(op) => {
            SessionCmd::Enchant(mw_network::authority::EnchantCmd::from_op(&op))
        }
        RemoteCmd::Attack { actor_id, seen } => SessionCmd::Attack { actor_id, seen },
        RemoteCmd::Boat { op, id, pos_mm } => SessionCmd::Boat { op, id, pos_mm },
        RemoteCmd::Vehicle { op, id, pos } => SessionCmd::Vehicle { op, id, pos },
        RemoteCmd::Gun(order) => SessionCmd::Gun(order),
        RemoteCmd::Deck(edit) => SessionCmd::Deck(edit),
        RemoteCmd::Crew { post, order } => SessionCmd::Crew { post, order },
        RemoteCmd::Village {
            op,
            id,
            pos_mm,
            offer,
        } => SessionCmd::Village {
            op,
            id,
            pos_mm,
            offer,
        },
        RemoteCmd::FeedHound { actor_id } => SessionCmd::FeedHound { actor_id },
        RemoteCmd::TendAnimal { actor_id } => SessionCmd::TendAnimal { actor_id },
        RemoteCmd::Inv {
            kind,
            slot,
            slot2,
            button,
        } => SessionCmd::Inv {
            kind,
            slot,
            slot2,
            button,
            expect_rev: 0,
        },
        RemoteCmd::Craft { dim, mode } => SessionCmd::Craft { dim, mode },
        RemoteCmd::FillGrid {
            recipe_id,
            dim,
            mode,
            containers,
        } => SessionCmd::FillGrid {
            recipe_id,
            dim,
            mode,
            containers,
        },
        RemoteCmd::ChainCraft(spec) => SessionCmd::ChainCraft(mw_net::ChainCraftCmd {
            dim: spec.dim,
            steps: spec
                .steps
                .into_iter()
                .map(|s| (s.recipe_id, s.runs))
                .collect(),
            containers: spec.containers,
            reuse_held: spec.reuse_held,
        }),
        RemoteCmd::Throw { from, count, aim } => SessionCmd::Throw { from, count, aim },
        RemoteCmd::PasteBlocks(cells) => SessionCmd::PasteBlocks(cells),
        RemoteCmd::Palette { item, button } => SessionCmd::Palette { item, button },
        RemoteCmd::PickBlock {
            pos,
            with_data,
            slot,
        } => SessionCmd::PickBlock {
            pos,
            with_data,
            slot,
        },
        RemoteCmd::Container {
            pos,
            kind,
            slot,
            count,
        } => SessionCmd::Container {
            pos,
            kind,
            slot,
            count,
            expect_rev: 0,
        },
        // 只使用原格；与放置共用线上的主手命令，命中面不参与名单与工具判定。
        RemoteCmd::VacuumCard { pos }
        | RemoteCmd::ToolUse { pos }
        | RemoteCmd::FarmSweep { pos } => SessionCmd::UseBlock {
            pos,
            face: 2,
            hand: 0,
            look: mw_world::LOOK_NONE,
        },
        RemoteCmd::CutFace { pos, face } => SessionCmd::Vault {
            pos,
            op: mw_net::VaultOp::CutFace { face },
        },
        RemoteCmd::Bucket { pos, face } => SessionCmd::UseBlock {
            pos,
            face,
            hand: 0,
            look: mw_world::LOOK_NONE,
        },
        // 给自定义玩法包的右键：包不理时服务端不放置也不回拒绝。
        RemoteCmd::UseBlock { pos, face } => SessionCmd::UseBlock {
            pos,
            face,
            hand: 0,
            look: mw_world::LOOK_USE_ONLY,
        },
        RemoteCmd::Eat { slot } => SessionCmd::Eat { slot },
        RemoteCmd::Shoot { dir, held_ms } => SessionCmd::Shoot { dir, held_ms },
        RemoteCmd::Door { lower } => SessionCmd::Door { lower },
        RemoteCmd::Interact { pos } => SessionCmd::Interact { pos },
        RemoteCmd::Area(corners, sneak) => SessionCmd::Area(corners, sneak),
        RemoteCmd::Chip { pos, from } => SessionCmd::Chip { pos, from },
        RemoteCmd::Sleep { bed } => SessionCmd::Sleep { bed },
        RemoteCmd::Respawn => SessionCmd::Respawn,
        RemoteCmd::Intent { system, verb, arg } => SessionCmd::Intent { system, verb, arg },
    }
}
