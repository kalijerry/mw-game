//! 崩溃后按序重放交接日志，在开放入场之前完成。
//!
//! 对 `applied_upto` 之后的每条 `Applied` 记录，逐域比较当前修订：全部等于“提交前修订”
//! 则重做各域并把回执放回会话账本；全部等于“提交后修订”说明已含，跳过；其余情况停止
//! 并报告，服务不启动，现场保留。被 `Fault` 作废的序号与 `Sealed` 的处理见各分支。

use super::command::CommandReceipt;
use super::handoff::{split_output, HandoffLog};
use super::state::AuthorityState;
use super::terrain::TERRAIN_ID;
use anyhow::{anyhow, bail, Result};
use mw_journal::{Kind, Record};
use mw_mod_player::{PlayerDomain, PlayerStage};
use mw_runtime::action::Stage;
use mw_runtime::{Domain, RawCmd};
use mw_session::{OpId, PlayerId};
use std::collections::BTreeSet;

/// 重放结果，供启动日志与测试核对。
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Replayed {
    /// 重做的记录数。
    pub(super) redone: usize,
    /// 已含而跳过的记录数。
    pub(super) skipped: usize,
    /// 重建的封存数。
    pub(super) sealed: usize,
    /// 被作废的记录数。
    pub(super) voided: usize,
}

#[derive(PartialEq)]
enum Status {
    Pending,
    Included,
}

/// 重放 `applied_upto` 之后的全部记录。
pub(super) fn recover(st: &mut AuthorityState, applied_upto: u64) -> Result<Replayed> {
    let Some(log) = st.handoff.as_ref() else {
        return Ok(Replayed::default());
    };
    let records = read_all(log, applied_upto)?;
    let voided: BTreeSet<u64> = records
        .iter()
        .filter(|r| r.kind == Kind::Fault)
        .filter_map(|r| Some(u64::from_le_bytes(r.output.as_slice().try_into().ok()?)))
        .collect();
    let mut out = Replayed::default();
    for rec in &records {
        match rec.kind {
            Kind::Fault => {}
            _ if voided.contains(&rec.seq) => out.voided += 1,
            Kind::Sealed => {
                let (digest, _) = split_output(&rec.output)?;
                st.sessions.replay_commit(
                    PlayerId(rec.player),
                    OpId(rec.op),
                    digest,
                    super::recovery::NOT_EXECUTED.to_vec(),
                );
                out.sealed += 1;
            }
            Kind::Applied => {
                match redo(st, rec).map_err(|e| anyhow!("journal seq {}: {e}", rec.seq))? {
                    Status::Pending => out.redone += 1,
                    Status::Included => out.skipped += 1,
                }
            }
        }
    }
    Ok(out)
}

fn read_all(log: &HandoffLog, after: u64) -> Result<Vec<Record>> {
    log.journal()
        .scan(after)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| anyhow!("journal scan: {e}"))
}

fn current_rev(st: &mut AuthorityState, rec: &Record, name: &str) -> Result<u64> {
    if name == <PlayerDomain as Domain>::ID {
        st.ensure_player(PlayerId(rec.player), rec.now_ms)?;
        Ok(st.players.stable_rev(PlayerId(rec.player)))
    } else if name == TERRAIN_ID {
        Ok(st.world.revision(TERRAIN_ID).unwrap_or(0))
    } else {
        bail!("domain {name} cannot be replayed")
    }
}

fn redo(st: &mut AuthorityState, rec: &Record) -> Result<Status> {
    let (digest, logged_receipt) = split_output(&rec.output)?;
    let (mut before, mut after) = (0, 0);
    for (name, pre) in &rec.pre {
        let post = rec
            .domains
            .iter()
            .find(|d| &d.name == name)
            .map_or(*pre, |d| d.post_rev);
        let now = current_rev(st, rec, name)?;
        if now == *pre && post != *pre {
            before += 1;
        } else if now == post {
            after += 1;
        } else {
            bail!("domain {name} is at revision {now}, record expects {pre} or {post}");
        }
    }
    if before != 0 && after != 0 {
        bail!("domains disagree about whether the record is included");
    }
    if after != 0 || before == 0 {
        return Ok(Status::Included);
    }
    let mut receipt = logged_receipt.to_vec();
    for d in &rec.domains {
        if d.name == <PlayerDomain as Domain>::ID {
            let stage = PlayerStage::decode(&d.stage).map_err(|e| anyhow!("player stage: {e}"))?;
            st.players
                .commit_stage(PlayerId(rec.player), stage, rec.now_ms);
        } else {
            let expected_revision = st.world.revision(&d.name).unwrap_or(0);
            let done = st
                .world
                .submit(RawCmd {
                    target: d.name.clone(),
                    player: rec.player,
                    op: rec.op,
                    expected_revision,
                    payload: d.stage.clone(),
                })
                .map_err(|e| anyhow!("redo submit: {e:?}"))?;
            if receipt.is_empty() && d.name == TERRAIN_ID {
                let parsed: CommandReceipt = super::exec::parse_receipt(&done)?;
                st.mark_chunk_dirty(parsed.chunk);
                receipt = parsed.encode().to_vec();
            }
        }
    }
    if !receipt.is_empty() {
        st.sessions
            .replay_commit(PlayerId(rec.player), OpId(rec.op), digest, receipt);
    }
    Ok(Status::Pending)
}
