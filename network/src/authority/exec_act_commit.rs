//! 挖掘、使用、拾取与箱包互转的提交：先落日志，再提交世界里的唯一写者，最后提交玩家表与容器。

use super::command::{AuthorityCommand, CommandReceipt};
use super::handoff::Ledger;
use super::state::AuthorityState;
use super::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{anyhow, bail, Result};
use mw_actions::base::BaseStages;
use mw_actions::base::BaseViews;
use mw_actions::enchant::{plan_dig, DigState, DigTuning, DigWorld};
use mw_actions::{Action, HandoffKind, Outcome};
use mw_coord::{coord, Coord};
use mw_journal::Handoff;
use mw_mod_drops::DROPS_ID;
use mw_mod_factory::FactoryStage;
use mw_mod_terrain::TerrainStage;
use mw_runtime::action::{Pin, Scope, ScopeKey, Stage};
use mw_runtime::{GroupCmd, Part as WorldPart, RawCmd};
use mw_session::{Digest, OpId, PlayerId};
use mw_world::{ChunkPos, CHUNK_SIZE};
use std::collections::BTreeSet;

mod port_spill;

/// 通过核对、等待提交的操作。
pub(super) struct Planned {
    pub(super) outcome: Outcome<BaseStages>,
    /// 回执里的目标区块。
    pub(super) chunk: ChunkPos,
}

pub(super) fn chunk_of_cell(pos: [Coord; 3]) -> ChunkPos {
    let [x, y, z] = pos.map(|v| v.div_euclid(coord(CHUNK_SIZE)));
    ChunkPos::new(x, y, z)
}

/// 整机会伸进隔壁区块，写到的每个区块都要有编辑权。
pub(super) fn may_write(
    st: &AuthorityState,
    ticket: &[u8; 32],
    terrain: &TerrainStage,
) -> Result<()> {
    let chunks: BTreeSet<ChunkPos> = terrain.iter().map(|(p, _)| chunk_of_cell(p)).collect();
    let mut chunks = chunks.into_iter();
    if chunks.any(|c| st.grants.can_edit(ticket, c).is_none()) {
        bail!("chunk access denied");
    }
    Ok(())
}

/// 提交：先落日志，再提交世界里的唯一写者（失败则状态未变，写作废标记），最后玩家表（不可失败）。
pub(super) fn commit(
    st: &mut AuthorityState,
    who: (PlayerId, OpId, u64, Digest),
    cmd: &AuthorityCommand,
    planned: Planned,
) -> Result<CommandReceipt> {
    let Planned { outcome, chunk } = planned;
    let parts = (chunk, outcome.stages, outcome.handoff);
    commit_stages(st, who, cmd, parts, None)
}

/// 同 [`commit`]，各域差量直接给出；`extra` 是另外要生成掉落的命令行。
pub(super) fn commit_stages(
    st: &mut AuthorityState,
    who: (PlayerId, OpId, u64, Digest),
    cmd: &AuthorityCommand,
    parts: (ChunkPos, BaseStages, Option<HandoffKind>),
    extra: Option<Vec<u8>>,
) -> Result<CommandReceipt> {
    commit_all(st, who, cmd, parts, (extra, FactoryStage::default()))
}

/// 同 [`commit`]，另带一步工厂差量（整体搬迁）。
pub(super) fn commit_move(
    st: &mut AuthorityState,
    who: (PlayerId, OpId, u64, Digest),
    cmd: &AuthorityCommand,
    planned: Planned,
    factory: FactoryStage,
) -> Result<CommandReceipt> {
    let Planned { outcome, chunk } = planned;
    let parts = (chunk, outcome.stages, outcome.handoff);
    commit_all(st, who, cmd, parts, (None, factory))
}

fn commit_all(
    st: &mut AuthorityState,
    who: (PlayerId, OpId, u64, Digest),
    cmd: &AuthorityCommand,
    (chunk, stages, handoff_kind): (ChunkPos, BaseStages, Option<HandoffKind>),
    (extra, factory): (Option<Vec<u8>>, FactoryStage),
) -> Result<CommandReceipt> {
    let (player, op, now, _) = who;
    let spilled = port_spill::plan(st, player, &stages.terrain)?;
    let BaseStages {
        player: player_stage,
        terrain,
        containers,
        drops,
    } = stages;
    let mut world_writes = Vec::new();
    if !terrain.is_empty() {
        let lines = terrain
            .iter()
            .map(|(p, b)| {
                let name = st
                    .catalog
                    .block_names
                    .get(b.0 as usize)
                    .ok_or_else(|| anyhow!("block"))?;
                Ok(format!("place {} {} {} {name}", p[0], p[1], p[2]))
            })
            .collect::<Result<Vec<_>>>()?;
        world_writes.push((TERRAIN_ID, lines.join("\n").into_bytes()));
    }
    let mut fallen = match Stage::is_empty(&drops) {
        true => None,
        false => Some(super::exec_throw::payload(st, player, cmd, &drops)?),
    };
    for extra in extra.into_iter().chain(spilled.lines()) {
        let all = fallen.get_or_insert_with(Vec::new);
        if !all.is_empty() {
            all.push(b'\n');
        }
        all.extend(extra);
    }
    world_writes.extend(fallen.map(|bytes| (DROPS_ID, bytes)));
    if world_writes.is_empty() && Stage::is_empty(&containers) && Stage::is_empty(&player_stage) {
        bail!("empty outcome");
    }
    let placed = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .map_or(0, |(_, t)| t.placements);
    // 回执在提交前就可确定：有世界写者时取首个世界写者修订加一（地形与掉落同组时地形在前），
    // 放置计数加地形行数；只改容器时是目标容器的修订加一。写进日志，重放后与崩溃前一致。
    let expected = match world_writes.first() {
        Some((target, _)) => CommandReceipt {
            chunk,
            revision: st.world.revision(target).unwrap_or(0) + 1,
            placements: placed + terrain.len() as u64,
        },
        None => CommandReceipt {
            chunk,
            revision: match cmd {
                AuthorityCommand::Container { pos, .. } => st.chests.pos_rev(*pos) + 1,
                _ => 0,
            },
            placements: placed,
        },
    };
    // 工厂差量排在地形前面：重放时先搬内容，再动方块。
    let mut parts = Vec::new();
    parts.extend(st.factory_part(&factory));
    parts.extend(spilled.part(st));
    for (target, payload) in &world_writes {
        parts.push(st.world_part(target, (player.0, op.0), payload));
    }
    parts.extend(st.player_part(player, &player_stage));
    parts.extend(st.chest_part(&containers));
    let handoff = match handoff_kind {
        Some(HandoffKind::Pickup) => Handoff::Pickup,
        Some(HandoffKind::BreakContainer) => Handoff::Unbox,
        Some(HandoffKind::ContainerTransfer) => Handoff::Transfer,
        Some(HandoffKind::Relic) => Handoff::Relic,
        None => Handoff::None,
    };
    let game_op = (player, op, st.world.now_ms(), who.3);
    let logged = st.log_parts(Ledger::Command, game_op, handoff, parts, &expected.encode())?;
    let mut receipt = expected;
    if world_writes.len() == 1 {
        let (target, payload) = world_writes.pop().unwrap();
        let expected_revision = st.world.revision(target).unwrap_or(0);
        match st.world.submit(RawCmd {
            target: target.into(),
            player: player.0,
            op: op.0,
            expected_revision,
            payload,
        }) {
            Ok(r) => receipt.revision = r.revision,
            Err(e) => {
                st.void_logged(logged, player, op, now);
                bail!("submit failed: {e:?}");
            }
        }
    } else if world_writes.len() > 1 {
        let group_parts = world_writes
            .into_iter()
            .map(|(target, payload)| WorldPart {
                target: target.into(),
                expected_revision: st.world.revision(target).unwrap_or(0),
                payload,
            })
            .collect();
        match st.world.submit_group(GroupCmd {
            player: player.0,
            op: op.0,
            parts: group_parts,
        }) {
            Ok(rs) => {
                if let Some(first) = rs.first() {
                    receipt.revision = first.revision;
                }
            }
            Err(e) => {
                st.void_logged(logged, player, op, now);
                bail!("submit failed: {e:?}");
            }
        }
    }
    // 世界写者已成功；玩家表与容器的提交对已核对的修订不可失败。
    spilled.apply(st);
    if let Some(host) = st.dim.factory.as_mut() {
        // 只会是整体搬迁（或空差量）：搬停放内容不会失败。
        host.commit(&factory)?;
    }
    st.players.commit_stage(player_stage, st.world.now_ms());
    st.dim.chests.commit(containers, st.dim.world.now_ms());
    let commit_ms = st.world.now_ms();
    for (pos, block) in terrain
        .iter()
        .take(super::service::inspect::MAX_BATCH_RECORD)
    {
        let name = st
            .catalog
            .block_names
            .get(block.0 as usize)
            .map_or("?", String::as_str);
        st.debug.inspect_log.record(
            commit_ms,
            mw_optrace::history::HistoryTarget::Block(pos),
            mw_optrace::history::ChangeCause::Player {
                player: player.0,
                op: op.0,
            },
            format!("set {name}"),
        );
    }
    for (pos, block) in terrain.iter() {
        st.track_vacuum_block(
            pos,
            Some(block) == st.catalog.block_table.id(mw_factory_host::VACUUM_BLOCK),
        );
    }
    let touched: BTreeSet<ChunkPos> = terrain.iter().map(|(p, _)| chunk_of_cell(p)).collect();
    for pos in touched {
        st.mark_chunk_dirty(pos);
    }
    receipt.placements = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .map_or(0, |(_, t)| t.placements);
    debug_assert_eq!(receipt, expected);
    Ok(receipt)
}

/// 挖掘动作按铭刻结算的改动；其他动作和没有铭刻的挖掘返回 `None`。
pub(super) fn tune(
    views: &BaseViews<'_>,
    player: u64,
    action: &Action,
    world: &DigWorld,
    state: &mut DigState,
) -> Option<DigTuning> {
    match action {
        Action::Break { pos, .. } => plan_dig(views, player, *pos, world, state),
        _ => None,
    }
}

/// 客户端带了区块修订时钉住它；0 表示不核对。
pub(super) fn pin_chunk(expect: &mut Vec<Pin>, pos: [Coord; 3], rev: u64) {
    if rev != 0 {
        expect.push(Pin {
            scope: Scope {
                domain: TERRAIN_ID,
                key: ScopeKey::Chunk(pos.map(|v| v.div_euclid(coord(CHUNK_SIZE)))),
            },
            rev,
        });
    }
}

/// 挖掘提交之后结算铭刻的身体代价：贪婪多耗饱食，过热烫伤一点。
pub(super) fn after_dig(st: &mut AuthorityState, player: PlayerId, dug: &DigTuning) -> Result<()> {
    if dug.exhaustion() > 0 {
        let activity = mw_mod_diet::Activity {
            blocks_broken: dug.exhaustion(),
            ..Default::default()
        };
        st.life.diets.record_activity(player.0, activity);
    }
    if dug.burns() && st.server.srv_world.gamerules.fire_damage {
        st.hurt(player, 1, mw_mod_vitals::DamageSource::Fire)?;
    }
    Ok(())
}
