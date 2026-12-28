//! `/tick <freeze on|freeze off|step>`：停住整个世界的推进，再一拍一拍地走。
//!
//! 给调试用（单机的 F3+H、F3+N）。停住时指令、查询和改动照常受理和下发，只有按游戏时间走的
//! 规则不动。只有房主和管理员能用；只记在内存里，重新开服就恢复。

use super::{ServerCommand, ServerCommandOutcome, ServerCommandReceipt};
use crate::authority::state::AuthorityState;
use anyhow::{bail, ensure, Result};
use mw_session::PlayerId;

/// `/tick` 的子操作。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TickOp {
    /// 停住或继续。
    Freeze(bool),
    /// 停着的时候走一拍。
    Step,
}

/// 世界停没停，还欠几拍没走。
#[derive(Default)]
pub(in crate::authority) struct Hold {
    held: bool,
    steps: u32,
}

impl Hold {
    /// 这一拍该不该推进世界；停着时用掉一步。
    pub(in crate::authority) fn advance(&mut self) -> bool {
        if !self.held {
            return true;
        }
        let step = self.steps > 0;
        self.steps = self.steps.saturating_sub(1);
        step
    }
}

pub(super) fn parse(args: &[&str]) -> Result<ServerCommand> {
    let op = match args {
        ["freeze", "on"] => TickOp::Freeze(true),
        ["freeze", "off"] => TickOp::Freeze(false),
        ["step"] => TickOp::Step,
        _ => bail!("usage: /tick <freeze on|freeze off|step>"),
    };
    Ok(ServerCommand::Tick(op))
}

pub(in crate::authority) fn run(
    st: &mut AuthorityState,
    player: PlayerId,
    op: TickOp,
) -> Result<ServerCommandReceipt> {
    let host = st.grants.host().is_some_and(|(id, _)| id == player);
    ensure!(
        host || st.grants.is_admin(player),
        "only the host or an admin can use /tick"
    );
    let hold = &mut st.server.srv_world.hold;
    let message = match op {
        TickOp::Freeze(on) => {
            *hold = Hold { held: on, steps: 0 };
            if on {
                "tick frozen"
            } else {
                "tick resumed"
            }
        }
        TickOp::Step => {
            ensure!(hold.held, "tick is not frozen");
            hold.steps = hold.steps.saturating_add(1);
            "tick step"
        }
    };
    Ok(ServerCommandReceipt {
        outcome: ServerCommandOutcome::Applied,
        revision: 0,
        chunk: None,
        message: message.to_owned(),
    })
}
