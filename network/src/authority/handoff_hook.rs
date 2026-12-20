//! 命令执行入口的日志挂钩：执行代码只调这几个方法，不直接碰日志文件。

use super::handoff::AppliedOp;
use super::recovery::NOT_EXECUTED;
use super::state::AuthorityState;
use anyhow::{anyhow, Result};
use mw_journal::{DomainStage, Handoff};
use mw_session::{Digest, OpId, PlayerId};

/// 一次提交的日志句柄：记录序号，提交失败时用来作废。
pub(super) struct Logged(Option<u64>);

impl AuthorityState {
    /// 成功操作先落日志。没有日志（测试宿主）时直接放行。失败则调用方不得提交。
    pub(super) fn log_applied(&mut self, op: &AppliedOp<'_>) -> Result<Logged> {
        match self.handoff.as_mut() {
            Some(log) => Ok(Logged(Some(log.applied(op)?))),
            None => Ok(Logged(None)),
        }
    }

    /// 日志已写但世界提交失败：写作废标记，恢复时跳过该条。
    pub(super) fn void_logged(&mut self, logged: Logged, player: PlayerId, op: OpId, now: u64) {
        if let (Some(log), Logged(Some(seq))) = (self.handoff.as_mut(), logged) {
            // 作废标记写不进去时服务无法保证重放正确，停在这里比悄悄继续安全。
            log.voided(player.0, op.0, now, seq)
                .expect("journal void marker");
        }
    }

    /// 封存“未执行”：先写日志，再把结论放进会话账本，同号重放仍被拒。
    pub(super) fn seal_not_executed(
        &mut self,
        player: PlayerId,
        op: OpId,
        digest: Digest,
        now: u64,
    ) -> Result<()> {
        if let Some(log) = self.handoff.as_mut() {
            if let Err(e) = log.sealed(player.0, op.0, now, digest) {
                self.sessions.abort(player, op);
                return Err(e);
            }
        }
        self.sessions
            .commit(player, op, NOT_EXECUTED.to_vec())
            .map_err(|_| anyhow!("session commit failed"))
    }

    /// 玩家域的一条日志描述。`pre`、`post` 是跨重启稳定的修订。
    pub(super) fn player_record<'a>(
        who: (PlayerId, OpId, u64, Digest),
        handoff: Handoff,
        revs: (u64, u64),
        stage: Vec<u8>,
        receipt: &'a [u8],
    ) -> AppliedOp<'a> {
        let name = <mw_mod_player::PlayerDomain as mw_runtime::Domain>::ID.to_owned();
        let (player, op, now, digest) = who;
        AppliedOp {
            player: player.0,
            op: op.0,
            now_ms: now,
            digest,
            handoff,
            pre: vec![(name.clone(), revs.0)],
            domains: vec![DomainStage {
                name,
                post_rev: revs.1,
                stage,
            }],
            receipt,
        }
    }
}
