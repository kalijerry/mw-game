//! 权威端进度里程碑与玩家行为统计接线：事件记账、原子历练发奖与联机全服播报。
//!
//! 所有计数仅在权威端事务成功后提交；历练奖励 `Op::AwardXp` 与 `rewarded` 集合增量
//! 写入同一条交接日志记录（[`REWARD_DOMAIN`]），崩溃重放严格幂等、不重复发历练值。

use crate::authority::handoff::Ledger as Receipts;
use crate::authority::handoff_hook::Part;
use crate::authority::state::AuthorityState;
use anyhow::{ensure, Context, Result};
use mw_journal::Handoff;
use mw_mod_player::Op;
use mw_mod_vitals::DamageSource;
use mw_packs::quests::{AdvEvent, AdvFrame, AdvProgress, MoveKind, PlayerStats, MAX_ADV_KEY_LEN};
use mw_runtime::action::Stage;
use mw_session::{Digest, OpId, PlayerId};

/// 交接日志域名：记录每名玩家已发放历练奖励的里程碑增量与 `reward_rev`。
pub(in crate::authority) const REWARD_DOMAIN: &str = "advancement_rewards";
const MAX_REWARD_BATCH: usize = 1024;

/// 崩溃重放查询当前玩家发奖事务修订号。
pub(in crate::authority) fn current_rev(st: &AuthorityState, player: PlayerId) -> u64 {
    st.players.advancement_reward_rev(player)
}

/// 崩溃重放恢复 `rewarded` 集合与 `reward_rev`。
pub(in crate::authority) fn redo(
    st: &mut AuthorityState,
    player: PlayerId,
    stage: &[u8],
    post_rev: u64,
) -> Result<()> {
    let (rev, ids) = decode_reward_stage(stage)?;
    ensure!(rev == post_rev, "{REWARD_DOMAIN} stage revision mismatch");
    st.players.apply_advancement_reward(player, rev, &ids);
    Ok(())
}

fn encode_reward_stage(post_rev: u64, ids: &[String]) -> Vec<u8> {
    let mut out = post_rev.to_le_bytes().to_vec();
    out.extend_from_slice(&(ids.len() as u32).to_le_bytes());
    for id in ids {
        let bytes = id.as_bytes();
        out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
        out.extend_from_slice(bytes);
    }
    out
}

fn decode_reward_stage(stage: &[u8]) -> Result<(u64, Vec<String>)> {
    ensure!(stage.len() >= 12, "{REWARD_DOMAIN} stage too short");
    let rev = u64::from_le_bytes(stage[..8].try_into()?);
    let count = u32::from_le_bytes(stage[8..12].try_into()?) as usize;
    ensure!(count <= MAX_REWARD_BATCH, "{REWARD_DOMAIN} batch too large");
    let mut cur = &stage[12..];
    let mut ids = Vec::with_capacity(count);
    for _ in 0..count {
        ensure!(cur.len() >= 4, "{REWARD_DOMAIN} truncated entry length");
        let len = u32::from_le_bytes(cur[..4].try_into()?) as usize;
        ensure!(
            len <= MAX_ADV_KEY_LEN && cur.len() >= 4 + len,
            "{REWARD_DOMAIN} bad entry"
        );
        let id = std::str::from_utf8(&cur[4..4 + len])
            .context("decode advancement reward id")?
            .to_owned();
        ids.push(id);
        cur = &cur[4 + len..];
    }
    ensure!(cur.is_empty(), "{REWARD_DOMAIN} trailing bytes");
    Ok((rev, ids))
}

/// 对外暴露当前玩家的 `(里程碑进度, 行为统计)` 只读快照。
pub(in crate::authority) fn snapshot(
    st: &AuthorityState,
    player: PlayerId,
) -> (AdvProgress, PlayerStats) {
    (st.players.advancements(player), st.players.stats(player))
}

/// 记入一次里程碑事件并在成功后结算奖励与全服播报。
pub(in crate::authority) fn record_event(
    st: &mut AuthorityState,
    player: PlayerId,
    event: AdvEvent<'_>,
) {
    let now_ms = st.story.quest.clock();
    let unlocked = {
        let tree = &st.story.quest.adv_tree;
        st.players
            .with_advancements_mut(player, false, |p| p.record(tree, event, now_ms))
            .unwrap_or_default()
    };
    if !unlocked.is_empty() {
        st.players.mark_stats_dirty(player);
        settle(st, player);
    }
}

/// 原子结算已解锁里程碑的历练值奖励与全服聊天播报。
pub(in crate::authority) fn settle(st: &mut AuthorityState, player: PlayerId) {
    let pending = {
        let tree = &st.story.quest.adv_tree;
        let prog = st.players.advancements(player);
        prog.pending_xp_rewards(tree)
    };
    if !pending.is_empty() && st.players.is_present(player) {
        let total_xp = pending
            .iter()
            .fold(0u64, |acc, (_, xp)| acc.saturating_add(*xp));
        let ids: Vec<String> = pending.iter().map(|(id, _)| id.clone()).collect();
        let pre_rev = st.players.advancement_reward_rev(player);
        let post_rev = pre_rev.saturating_add(1);
        let planned = if total_xp > 0 {
            st.players
                .plan_all(player, vec![Op::AwardXp { amount: total_xp }])
        } else {
            Ok(mw_mod_player::PlayerStage::default())
        };
        match planned {
            Ok(stage) => {
                let mut parts: Vec<Part> = st.player_part(player, &stage).into_iter().collect();
                parts.push(Part {
                    name: REWARD_DOMAIN.to_owned(),
                    pre: pre_rev,
                    post: post_rev,
                    stage: encode_reward_stage(post_rev, &ids),
                });
                let now = st.world.now_ms();
                let seq = st.players.stable_rev(player).saturating_add(1);
                let who = (player, OpId(seq), now, Digest(0));
                match st.log_parts(Receipts::Server, who, Handoff::None, parts, &[]) {
                    Ok(_) => {
                        if !Stage::is_empty(&stage) {
                            st.players.commit_player(player, stage, now);
                        }
                        st.players.apply_advancement_reward(player, post_rev, &ids);
                    }
                    Err(e) => {
                        eprintln!("mw-network: advancement xp reward skipped: {e:#}");
                    }
                }
            }
            Err(e) => {
                eprintln!("mw-network: advancement xp plan failed: {e:#}");
            }
        }
    }
    let to_announce = {
        let tree = &st.story.quest.adv_tree;
        st.players
            .with_advancements_mut(player, false, |p| p.take_announcements(tree))
            .unwrap_or_default()
    };
    if !to_announce.is_empty() {
        st.players.mark_stats_dirty(player);
        let name = st
            .grants
            .display_name(player)
            .unwrap_or_else(|| format!("玩家 #{}", player.0));
        for id in to_announce {
            let Some(node) = st.story.quest.adv_tree.get(&id) else {
                continue;
            };
            let kind = match node.frame {
                AdvFrame::Task => "进度",
                AdvFrame::Goal => "目标",
                AdvFrame::Challenge => "挑战",
            };
            let title = node.title.get("zh");
            let text = format!("[{kind}] {name} 达成了「{title}」");
            if let Err(e) = st.online.chat.system_notice(text) {
                eprintln!("mw-network: advancement broadcast skipped: {e:#}");
            }
        }
    }
}

/// 累计移动距离与跳跃统计（只采信权威步长）。
pub(in crate::authority) fn record_movement(
    st: &mut AuthorityState,
    player: PlayerId,
    kind: MoveKind,
    mm: u64,
    jumped: bool,
) {
    if mm == 0 && !jumped {
        return;
    }
    let total_mm = st.players.with_stats_mut(player, true, |s| {
        if jumped {
            s.add_jump(1);
        }
        if mm > 0 {
            s.add_move_mm(kind, mm)
        } else {
            s.general.move_mm(kind)
        }
    });
    if let Some(total_mm) = total_mm {
        if mm > 0 {
            record_event(
                st,
                player,
                AdvEvent::DistanceTotal {
                    kind: kind.key(),
                    total_mm,
                },
            );
        }
        if jumped {
            record_event(st, player, AdvEvent::Jumped(1));
        }
    }
}

/// 睡觉成功后按普通床 / 草席床分别记账。
pub(in crate::authority) fn record_sleep(
    st: &mut AuthorityState,
    player: PlayerId,
    straw_bed: bool,
) {
    st.players.with_stats_mut(player, true, |s| {
        if straw_bed {
            s.add_straw_bed_sleep(1);
        } else {
            s.add_bed_sleep(1);
        }
    });
    let ev = if straw_bed {
        AdvEvent::SleptStrawBed
    } else {
        AdvEvent::SleptBed
    };
    record_event(st, player, ev);
}

/// 村民交易成交后记账。
pub(in crate::authority) fn record_trade(st: &mut AuthorityState, player: PlayerId) {
    st.players.with_stats_mut(player, true, |s| s.add_trade(1));
    record_event(st, player, AdvEvent::Traded(1));
}

/// 玩家死亡时累计死亡次数；若死于生物攻击则记入被击杀生物种类。
pub(in crate::authority) fn record_death(
    st: &mut AuthorityState,
    player: PlayerId,
    cause: DamageSource,
) {
    let mob_kind = match cause {
        DamageSource::Mob(mob_id) => st.wildlife.kind_name(u64::from(mob_id)),
        _ => None,
    };
    st.players.with_stats_mut(player, true, |s| {
        s.add_death(1);
        if let Some(kind) = &mob_kind {
            s.add_mob_killed_by(kind, 1);
        }
    });
}

/// 每秒一次巡查：按游戏时间推进游玩时长、判定维度抵达与补齐待发奖励。
pub(in crate::authority) fn step_player(
    st: &mut AuthorityState,
    player: PlayerId,
    world_ms: u64,
    dim: &str,
) {
    st.players.add_play_time(player, world_ms);
    record_event(st, player, AdvEvent::VisitedDim(dim));
    settle(st, player);
}
