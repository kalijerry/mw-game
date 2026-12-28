//! `/quests <reload|export>`：手改了世界里的 `quests.json` 后重读，或把整本任务书导出。
//! 只有房主和管理员能用。

use super::{ServerCommand, ServerCommandOutcome, ServerCommandReceipt};
use crate::authority::state::AuthorityState;
use anyhow::{bail, ensure, Result};
use mw_session::PlayerId;

/// `/quests` 的子操作。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuestsOp {
    /// 重读自定义层。
    Reload,
    /// 整套导出。
    Export,
}

pub(super) fn parse(args: &[&str]) -> Result<ServerCommand> {
    let op = match args {
        ["reload"] => QuestsOp::Reload,
        ["export"] => QuestsOp::Export,
        _ => bail!("usage: /quests <reload|export>"),
    };
    Ok(ServerCommand::Quests(op))
}

pub(in crate::authority) fn run(
    st: &mut AuthorityState,
    player: PlayerId,
    op: QuestsOp,
) -> Result<ServerCommandReceipt> {
    let host = st.grants.host().is_some_and(|(id, _)| id == player);
    ensure!(
        host || st.grants.is_admin(player),
        "only the host or an admin can use /quests"
    );
    let message = match op {
        QuestsOp::Reload => {
            st.story.quest.reload()?;
            "quest book reloaded".to_owned()
        }
        QuestsOp::Export => format!("quest book exported to {}", st.story.quest.export()?),
    };
    Ok(ServerCommandReceipt {
        outcome: ServerCommandOutcome::Applied,
        revision: 0,
        chunk: None,
        message,
    })
}
