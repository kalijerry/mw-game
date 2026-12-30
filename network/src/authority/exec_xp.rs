//! 服务端历练发放辅助：天然矿石采掘（防刷）、熔炉输出取物与首次合成里程碑。

use super::command::AuthorityCommand;
use super::state::AuthorityState;
use super::terrain::{TerrainSnapshot, TERRAIN_ID};
use mw_actions::enchant::furnace_delta_xp;
pub(super) use mw_actions::enchant::inv_counts;
use mw_actions::face_neighbor;
use mw_coord::Coord;
use mw_mod_containers::FURNACE_OUTPUT_SLOT;
use mw_mod_player::Op;
use mw_session::PlayerId;
use mw_world::BlockPos;

/// 动作执行前采集的历练结算快照。
pub(super) enum XpBefore {
    Break {
        pos: [Coord; 3],
        name: String,
        hardness_ms: u32,
        furnace_xp: u64,
    },
    Use {
        pos: [Coord; 3],
        face: u8,
        prev_block: Option<String>,
    },
    FurnaceOut {
        pos: [Coord; 3],
        item: Option<(String, u32)>,
    },
    None,
}

fn block_at(st: &AuthorityState, pos: [Coord; 3]) -> Option<(String, u32)> {
    let snap = st.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID)?.1;
    let cell = BlockPos::new(pos[0], pos[1], pos[2]);
    let chunk = snap.chunks.get(&cell.chunk())?;
    let id = chunk.get(cell.local());
    let name = st.catalog.block_names.get(id.0 as usize)?.clone();
    let hardness_ms = st.catalog.block_table.spec(id).map_or(0, |s| s.hardness_ms);
    Some((name, hardness_ms))
}

fn furnace_out_at(st: &AuthorityState, pos: [Coord; 3]) -> Option<(String, u32)> {
    let c = st.chests.containers.get(pos)?;
    if !c.is_furnace() {
        return None;
    }
    let slot = c
        .slots()
        .get(FURNACE_OUTPUT_SLOT as usize)
        .copied()
        .flatten()?;
    Some((st.players.registry().get(slot.item).key.clone(), slot.count))
}

/// 在权威动作提交前采样所需方块/熔炉信息。
pub(super) fn capture(st: &AuthorityState, player: PlayerId, cmd: &AuthorityCommand) -> XpBefore {
    if st.creative(player) {
        return XpBefore::None;
    }
    match *cmd {
        AuthorityCommand::Break { pos, .. } => {
            let Some((name, hardness_ms)) = block_at(st, pos) else {
                return XpBefore::None;
            };
            let furnace_xp = st.chests.stored_furnace_xp(pos);
            XpBefore::Break {
                pos,
                name,
                hardness_ms,
                furnace_xp,
            }
        }
        AuthorityCommand::Use { pos, face, .. } => {
            let prev_block = face_neighbor(pos, face).and_then(|t| block_at(st, t).map(|(n, _)| n));
            XpBefore::Use {
                pos,
                face,
                prev_block,
            }
        }
        AuthorityCommand::Container { pos, .. } => XpBefore::FurnaceOut {
            pos,
            item: furnace_out_at(st, pos),
        },
        _ => XpBefore::None,
    }
}

/// 在权威动作提交成功后登记玩家放置的矿石或发放历练点数。
pub(super) fn settle(
    st: &mut AuthorityState,
    player: PlayerId,
    before: XpBefore,
    dug: Option<&mw_actions::enchant::DigTuning>,
) {
    let xp = match before {
        XpBefore::Break {
            pos,
            name,
            hardness_ms,
            furnace_xp,
        } => {
            let mine = st.life.xp.settle_break(pos, hardness_ms, &name);
            let bonus = dug.map_or(mine, |d| d.xp(mine));
            award_xp(st, player, bonus.saturating_add(furnace_xp));
            return;
        }
        XpBefore::Use {
            pos,
            face,
            prev_block,
        } => {
            if let Some(target) = face_neighbor(pos, face) {
                if let Some((name, _)) = block_at(st, target) {
                    if prev_block.as_deref() != Some(name.as_str()) {
                        st.life.xp.mark_placed(target, &name);
                    }
                }
            }
            0
        }
        XpBefore::FurnaceOut { pos, item: before } => {
            let after = furnace_out_at(st, pos);
            let stored = st.chests.stored_furnace_xp(pos);
            if stored > 0 {
                if let Some((key, prev_count)) = before.as_ref() {
                    let now_count = after
                        .as_ref()
                        .filter(|(k, _)| k == key)
                        .map_or(0, |(_, n)| *n);
                    if now_count < *prev_count {
                        st.chests
                            .take_furnace_output_xp(pos, prev_count - now_count, now_count)
                    } else {
                        0
                    }
                } else {
                    0
                }
            } else {
                furnace_delta_xp(before.as_ref(), after.as_ref())
            }
        }
        XpBefore::None => 0,
    };
    // 贪婪诅咒只加成采掘历练。
    award_xp(st, player, dug.map_or(xp, |d| d.xp(xp)));
}

/// 把首次合成里程碑 `Op::AwardXp` 合并进 `stage`，确保单次原子提交与 `receipt.revision` 一致。
pub(super) fn merge_craft_xp(
    st: &mut AuthorityState,
    player: PlayerId,
    before: std::collections::BTreeMap<String, u32>,
    stage: &mut mw_mod_player::PlayerStage,
) {
    let Some(core) = st.players.core(player).cloned() else {
        return;
    };
    let mut trial = mw_mod_player::PlayersState::new(st.players.reg.clone());
    trial.insert(player.0, core, 0);
    mw_mod_player::commit(&mut trial, stage.clone(), 0);
    let Some(after_core) = trial.core(player.0) else {
        return;
    };
    let after = inv_counts(after_core.active(), st.players.registry());
    let total = st
        .life
        .xp
        .claim_first_craft_diff(player.0, &before, &after, st.players.registry());
    if total > 0 {
        use mw_runtime::action::Domain;
        let _ = mw_mod_player::PlayerDomain::apply(
            &st.players.state,
            stage,
            &mw_mod_player::Plan {
                player: player.0,
                op: Op::AwardXp { amount: total },
            },
        );
    }
}

/// 把非零历练点数直接经 `PlayerDomain` 提交到权威玩家状态。
pub(super) fn award_xp(st: &mut AuthorityState, player: PlayerId, amount: u64) {
    if amount == 0 {
        return;
    }
    if let Ok(stage) = st.players.plan(player, Op::AwardXp { amount }, None) {
        let now_ms = st.world.now_ms();
        st.players.commit_player(player, stage, now_ms);
    }
}
