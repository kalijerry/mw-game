//! 进食、开门与睡觉的执行与提交：经 `run_life` 核对，先落交接日志，再提交世界里的唯一写者
//! （开门的地形），最后提交玩家、饮食与环境。
//!
//! 被拒时与其他命令一致：把“未执行”封存在原操作号下，同号重放仍被拒，不会再次进食、开门或睡觉。
//! 回执沿用 28 字节 [`CommandReceipt`]，在提交前就能确定，写进日志，重放后与崩溃前一致：
//! 开门是地形修订加一与累计放置数（上下两格各算一次）；进食是饮食域的稳定修订加一；
//! 睡觉是玩家域的稳定修订加一（重生点绑定总会生效，跳没跳夜由环境域另记，见下）。
//! 环境域没有跨重启稳定的修订（每刻推进，管理命令改时间也不进日志），睡觉跳夜在日志里以“太阳偏移”
//! 作修订：重放时当前偏移等于提交后值就算已含，其余一律重做（绝对写入）。崩溃会让模拟时钟回到
//! 上次存档，所以重做后的相位只保证落在当时算出的日出偏移上，不保证与崩溃前同一毫秒。

use super::act_terrain::LocalTerrain;
use super::command::{chunk_of_block, AuthorityCommand, CommandReceipt};
use super::handoff::Ledger;
use super::handoff_hook::Part;
use super::life_plan::Planned;
use super::recovery::Refusal;
use super::state::AuthorityState;
use super::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{anyhow, bail, Result};
use mw_actions::base::BaseStages;
use mw_actions::life::LifeStages;
use mw_coord::Coord;
use mw_journal::Handoff;
use mw_mod_environment::EnvironmentStage;
use mw_mod_terrain::TerrainRead;
use mw_runtime::action::Stage;
use mw_runtime::RawCmd;
use mw_session::{Digest, OpId, PlayerId};

/// 交接日志里的环境域名。
pub(super) const ENV_JOURNAL_DOMAIN: &str = "authority-environment";

/// 已通过票据与会话准入的进食、开门与睡觉命令。拒绝时状态未变，结论封存为未执行。
pub(super) fn run_life_cmd(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, Digest),
    cmd: &AuthorityCommand,
    now: u64,
) -> Result<CommandReceipt> {
    let (player, op, digest) = who;
    if let AuthorityCommand::Sleep { bed } = *cmd {
        if explode_straw_bed_if_foreign(st, player, bed)? {
            return settle(st, who, now, Err(anyhow!("straw bed exploded")));
        }
    }
    if let AuthorityCommand::Eat { slot } = *cmd {
        let is_milk = st
            .players
            .state
            .core(player.0)
            .and_then(|c| c.inv.inv.get(usize::from(slot)))
            .is_some_and(|s| {
                mw_sandbox::brewing_recipes::is_milk_bucket(&st.players.registry().get(s.item).key)
            });
        if is_milk {
            let done = st.drink_milk_bucket(player, slot).map(|()| CommandReceipt {
                chunk: mw_world::ChunkPos::new(0, 0, 0),
                revision: st.life.vitals.stable_rev(player.0),
                placements: 0,
            });
            return settle(st, who, now, done);
        }
    }
    let splash = match *cmd {
        AuthorityCommand::Eat { slot } => st.splash_in(player, slot),
        _ => None,
    };
    let done = st
        .plan_life(ticket, (player, op), cmd)
        .and_then(|p| commit(st, (player, op, now, digest), cmd, p));
    let receipt = settle(st, who, now, done)?;
    if let Some(key) = splash {
        st.splash_share(player, &key, now)?;
    }
    Ok(receipt)
}

/// 命令有了结论：成功就把回执写进会话，失败就封存为未执行。两种情况都释放会话占用。
pub(super) fn settle(
    st: &mut AuthorityState,
    who: (PlayerId, OpId, Digest),
    now: u64,
    done: Result<CommandReceipt>,
) -> Result<CommandReceipt> {
    let (player, op, digest) = who;
    match done {
        Ok(receipt) => {
            let saved = st
                .online
                .sessions
                .commit(player, op, receipt.encode().to_vec())
                .map_err(|_| anyhow!("session commit failed"));
            st.online.sessions.disconnected(player, now);
            saved?;
            Ok(receipt)
        }
        Err(e) => {
            let why = Refusal::from_error(&e);
            let saved = st.seal_not_executed(player, op, digest, why);
            st.online.sessions.disconnected(player, now);
            saved?;
            Err(crate::RequestError::Rejected.into())
        }
    }
}

fn commit(
    st: &mut AuthorityState,
    who: (PlayerId, OpId, u64, Digest),
    cmd: &AuthorityCommand,
    planned: Planned,
) -> Result<CommandReceipt> {
    let (player, op, now, _) = who;
    let Planned { out, chunk } = planned;
    let LifeStages {
        base,
        vitals,
        diet,
        env,
        ..
    } = out.stages;
    let BaseStages {
        player: player_stage,
        terrain,
        containers,
        drops,
    } = base;
    if !Stage::is_empty(&vitals) || !Stage::is_empty(&containers) || !Stage::is_empty(&drops) {
        bail!("unsupported stage combination");
    }
    // 回执首字节是操作表给的类别，与命令一一对应。
    let head = match cmd {
        AuthorityCommand::Door { .. } => mw_actions::life::TAG_DOOR,
        AuthorityCommand::Sleep { .. } => mw_actions::life::TAG_SLEEP,
        _ => mw_actions::life::TAG_EAT,
    };
    if out.output.first() != Some(&head) || out.handoff.is_some() {
        bail!("unexpected life receipt");
    }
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
    let world_write = (!lines.is_empty()).then(|| lines.join("\n").into_bytes());
    let placed = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .map_or(0, |(_, t)| t.placements);
    let (revision, placements) = match cmd {
        AuthorityCommand::Door { .. } => (
            st.world.revision(TERRAIN_ID).unwrap_or(0) + 1,
            placed + lines.len() as u64,
        ),
        // 睡觉不用放置数，这一位告诉客户端跳没跳夜：跳了的话话由聊天栏说，界面不再重复。
        AuthorityCommand::Sleep { .. } => (
            st.players.stable_rev(player) + 1,
            u64::from(!Stage::is_empty(&env)),
        ),
        _ => (st.life.diets.stable_rev(player.0) + 1, placed),
    };
    let expected = CommandReceipt {
        chunk,
        revision,
        placements,
    };
    let mut parts: Vec<Part> = Vec::new();
    parts.extend(st.player_part(player, &player_stage));
    parts.extend(st.life.diets.part(player.0, &diet));
    parts.extend(env_part(st, &env));
    if let Some(payload) = &world_write {
        parts.push(st.world_part(TERRAIN_ID, (player.0, op.0), payload));
    }
    let logged = st.log_parts(
        Ledger::Command,
        who,
        Handoff::None,
        parts,
        &expected.encode(),
    )?;
    if let Some(payload) = world_write {
        let expected_revision = st.world.revision(TERRAIN_ID).unwrap_or(0);
        let sent = st.world.submit(RawCmd {
            target: TERRAIN_ID.into(),
            player: player.0,
            op: op.0,
            expected_revision,
            payload,
        });
        if let Err(e) = sent {
            st.void_logged(logged, player, op, now);
            bail!("submit failed: {e:?}");
        }
    }
    // 世界写者已成功；玩家、饮食与环境的提交对已核对的修订不可失败。
    let at = st.world.now_ms();
    st.players.commit_stage(player_stage, at);
    st.life.diets.commit(diet, at);
    if !Stage::is_empty(&env) {
        mw_mod_environment::commit(st.wildlife.environment_state_mut(), &env);
        st.wildlife.refresh_environment();
    }
    for (p, _) in terrain.iter() {
        st.mark_chunk_dirty(chunk_of_block(&p));
    }
    if let AuthorityCommand::Sleep { bed } = *cmd {
        let skipped = !Stage::is_empty(&env);
        // 草席床在 note_sleep 里就被销毁，床的信息要在那之前取。
        let is_straw = is_straw_bed_at(st, bed);
        let bed_name = bed_name_at(st, bed);
        st.note_sleep(player, bed, skipped);
        if skipped {
            if bed_name.is_some() {
                super::quest::advancements::record_sleep(st, player, is_straw);
            }
            // 草席床睡完即毁、不绑定重生点，不报重生提示。
            if !is_straw {
                let said = if bed_name.is_some() {
                    "已入睡至黎明，并绑定床铺重生点"
                } else {
                    "靠着篝火睡到了天亮（没有床，重生点不变）"
                };
                if let Err(e) = st.online.chat.tell(player, said.into()) {
                    eprintln!("mw-network: sleep notice skipped: {e:#}");
                }
            }
        }
    }
    if matches!(cmd, AuthorityCommand::Eat { .. }) {
        st.life.diets.mark_ate(player.0, st.world.now_ms());
    }
    Ok(expected)
}

/// 若 `at` 处是床（含普通床与草席床），返回其方块名；篝火等临时休息点返回 `None`。
fn bed_name_at(st: &AuthorityState, at: [Coord; 3]) -> Option<String> {
    let block = st.terrain_snapshot().ok().and_then(|snapshot| {
        let terrain =
            LocalTerrain::gather(snapshot, &st.catalog.block_table, &st.chunk_revs, at, at);
        terrain.block(at)
    });
    let name = block.and_then(|b| st.catalog.block_names.get(b.0 as usize))?;
    (mw_sandbox::bed::is_bed(name) || name.contains("straw_bed") || name.contains("mat_bed"))
        .then(|| name.clone())
}

fn is_straw_bed_at(st: &AuthorityState, at: [Coord; 3]) -> bool {
    st.terrain_snapshot()
        .ok()
        .and_then(|s| super::hand_use::campfire::block_at(s, at))
        .and_then(|b| st.catalog.block_names.get(b.0 as usize))
        .is_some_and(|n| mw_sandbox::bed::is_straw_bed(n))
}

/// 非主世界使用一次性草席床会爆裂销毁并造成爆炸伤害，不跳过黑夜也不改重生点。
fn explode_straw_bed_if_foreign(
    st: &mut AuthorityState,
    player: PlayerId,
    bed: [Coord; 3],
) -> Result<bool> {
    if st.route.dims.current(player).dim.is_main() || !is_straw_bed_at(st, bed) {
        return Ok(false);
    }
    let _ = st.land_bulk(&super::terrain::bulk::group(&[(bed, mw_world::BlockId(0))]))?;
    let _ = st.hurt(player, 4, mw_mod_vitals::DamageSource::Explosion);
    let _ = st.online.chat.tell(player, "草席床在异界炸裂了！".into());
    Ok(true)
}

/// 环境差量的日志部分：修订取太阳偏移（补码按 `u64` 存），提交前后相同则没有。
fn env_part(st: &mut AuthorityState, stage: &EnvironmentStage) -> Option<Part> {
    let post = stage.solar_offset_ms?;
    let pre = st.wildlife.environment_state_mut().env().solar_offset_ms();
    (pre != post).then(|| Part {
        name: ENV_JOURNAL_DOMAIN.to_owned(),
        pre: pre as u64,
        post: post as u64,
        stage: Stage::encode(stage),
    })
}
