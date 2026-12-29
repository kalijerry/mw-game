//! 被右键接手之后的结果：只回话，或带着要提交的改动。

use super::PostUse;
use crate::authority::command::{AuthorityCommand, CommandReceipt};
use crate::authority::exec_act::Planned;
use crate::authority::state::AuthorityState;
use anyhow::Result;
use mw_session::{Digest, OpId, PlayerId};

/// 被这里接手的右键：只回个话，或要提交一份改动。
pub(in crate::authority) enum Used {
    Quiet(CommandReceipt),
    Commit(Box<Planned>),
    /// 提交成功后才更新伴生工作站状态与聊天提示。
    CommitThen(Box<Planned>, Box<PostUse>),
    /// 整体搬迁：背包、地形和工厂里停放的内容一起提交。
    Move(Box<(Planned, mw_mod_factory::FactoryStage)>),
    /// 铜箱/雕像交互：地形、扣蜂蜡与铜傀儡域同日志提交。
    Copper(
        Box<(
            Planned,
            crate::authority::copper_golem::interact::CopperGolemEffect,
        )>,
    ),
}

impl Used {
    pub(in crate::authority) fn terrain(&self) -> Option<&mw_mod_terrain::TerrainStage> {
        match self {
            Used::Quiet(_) => None,
            Used::Commit(p) | Used::CommitThen(p, _) => Some(&p.outcome.stages.terrain),
            Used::Move(m) => Some(&m.0.outcome.stages.terrain),
            Used::Copper(c) => Some(&c.0.outcome.stages.terrain),
        }
    }

    pub(in crate::authority) fn finish(
        self,
        st: &mut AuthorityState,
        who: (PlayerId, OpId, u64, Digest),
        cmd: &AuthorityCommand,
    ) -> Result<CommandReceipt> {
        match self {
            Used::Quiet(receipt) => Ok(receipt),
            Used::Commit(p) => crate::authority::exec_act_commit::commit(st, who, cmd, *p),
            Used::CommitThen(p, post) => {
                let receipt = crate::authority::exec_act_commit::commit(st, who, cmd, *p)?;
                post.apply(st);
                Ok(receipt)
            }
            Used::Move(m) => crate::authority::exec_act_commit::commit_move(st, who, cmd, m.0, m.1),
            Used::Copper(c) => {
                crate::authority::copper_golem::journal::commit_block_use(st, who, cmd, c.0, c.1)
            }
        }
    }
}
