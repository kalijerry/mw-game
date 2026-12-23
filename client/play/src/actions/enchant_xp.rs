//! 单机历练发放结算：采掘天然矿石、熔炉取物与首次合成里程碑。

use super::LOCAL_PLAYER;
use crate::furnaces::FURNACE_OUTPUT_SLOT;
use crate::production::PlayState;
use mw_actions::enchant::{furnace_delta_xp, inv_counts};
use mw_actions::Action;
use mw_mod_containers::Containers;
use mw_mod_player::PlayersState;
use mw_mod_terrain::BlockPos as ArrPos;
use mw_world::{BlockAccess, BlockPos, BlockRegistry, Registry, World};
use std::collections::BTreeMap;

/// 动作提交前记录用于结算历练的只读快照。
pub(super) enum XpBefore {
    Break {
        pos: ArrPos,
        name: String,
        hardness_ms: u32,
    },
    FurnaceOut {
        item: Option<(String, u32)>,
    },
    Craft {
        counts: BTreeMap<String, u32>,
    },
    None,
}

/// 在动作提交前拍摄历练结算所需的最小只读状态。
pub(super) fn capture_xp(
    action: &Action,
    creative: bool,
    world: &World,
    reg: &Registry,
    boxes: &Containers,
    players: &PlayersState,
) -> XpBefore {
    if creative {
        return XpBefore::None;
    }
    match action {
        Action::Break { pos, .. } => {
            let Some(id) = world.block(BlockPos::new(pos[0], pos[1], pos[2])) else {
                return XpBefore::None;
            };
            let Some(def) = reg.def(id) else {
                return XpBefore::None;
            };
            XpBefore::Break {
                pos: *pos,
                name: def.name.clone(),
                hardness_ms: def.break_ms,
            }
        }
        Action::Container { pos, .. } => {
            let item = boxes
                .get(*pos)
                .filter(|c| c.is_furnace())
                .and_then(|c| c.slots().get(FURNACE_OUTPUT_SLOT).copied().flatten())
                .map(|s| (players.registry().get(s.item).key.clone(), s.count));
            XpBefore::FurnaceOut { item }
        }
        Action::Craft { .. } | Action::ChainCraft(_) => {
            let Some(core) = players.core(LOCAL_PLAYER) else {
                return XpBefore::None;
            };
            XpBefore::Craft {
                counts: inv_counts(core.active(), players.registry()),
            }
        }
        _ => XpBefore::None,
    }
}

/// 动作提交成功后更新防刷追踪器并向玩家发放历练。
pub(super) fn settle_xp(
    p: &mut PlayState,
    action: &Action,
    before: XpBefore,
    changed: &[BlockPos],
    (reg, world): (&Registry, &World),
    (boxes, players): (&Containers, &PlayersState),
) {
    if matches!(action, Action::UseBlock { .. }) {
        for &pos in changed {
            if let Some(id) = world.block(pos) {
                if let Some(def) = reg.def(id) {
                    p.actions.xp.mark_placed([pos.x, pos.y, pos.z], &def.name);
                }
            }
        }
    }
    match before {
        XpBefore::Break {
            pos,
            name,
            hardness_ms,
        } => {
            let xp = p.actions.xp.settle_break(pos, hardness_ms, &name);
            p.actions
                .ench
                .last_natural_xp
                .insert(BlockPos::new(pos[0], pos[1], pos[2]), xp);
            p.actions.progress.award_xp(xp);
        }
        XpBefore::FurnaceOut { item: before } => {
            let Action::Container { pos, .. } = action else {
                return;
            };
            let after = boxes
                .get(*pos)
                .filter(|c| c.is_furnace())
                .and_then(|c| c.slots().get(FURNACE_OUTPUT_SLOT).copied().flatten())
                .map(|s| (players.registry().get(s.item).key.clone(), s.count));
            p.actions
                .progress
                .award_xp(furnace_delta_xp(before.as_ref(), after.as_ref()));
        }
        XpBefore::Craft { counts } => {
            let Some(core) = players.core(LOCAL_PLAYER) else {
                return;
            };
            let after = inv_counts(core.active(), players.registry());
            let xp = p.actions.xp.claim_first_craft_diff(
                LOCAL_PLAYER,
                &counts,
                &after,
                players.registry(),
            );
            p.actions.progress.award_xp(xp);
        }
        XpBefore::None => {}
    }
}
