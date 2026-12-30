//! 挥击连续发送。
//!
//! 别的写操作一次只有一条在途；挥击不等上一下回来，最多同时 [`MAX_SWINGS`] 下，否则往返
//! 比挥击间隔长时出手就受限于往返时间。顺序仍然守着：有别的写操作在途时挥击等它，有挥击
//! 在途时别的写操作等挥击。结果不明的挥击只核账，绝不重发。
//! 还没发出的旧挥击只留最新一次。

use super::{writes::Pending, Worker};
use crate::{CommandFailure, PredictionId, SessionEvent};
use mw_network::authority::{AuthorityCommand, CommandOutcome};
use mw_network::RequestError;
use tokio::sync::mpsc;

/// 被顶掉的挥击带的说明，操作追踪靠它和真正的发送失败分开。
pub(crate) const SUPERSEDED: &str = "superseded by a newer swing";
pub(crate) const REAIMED: &str = "superseded by a newer aim";

/// 同时在途的挥击上限。400 毫秒一下，够往返 1.2 秒的线路。
const MAX_SWINGS: usize = 3;

/// 一下挥击的结果。
pub(super) struct Swung {
    pending: Pending,
    result: anyhow::Result<CommandOutcome>,
}

pub(super) struct Swings {
    tx: mpsc::UnboundedSender<Swung>,
    /// 主循环取走后自己等。
    pub(super) rx: Option<mpsc::UnboundedReceiver<Swung>>,
    out: usize,
}

impl Default for Swings {
    fn default() -> Self {
        let (tx, rx) = mpsc::unbounded_channel();
        Self {
            tx,
            rx: Some(rx),
            out: 0,
        }
    }
}

pub(super) fn is_swing(cmd: &AuthorityCommand) -> bool {
    matches!(cmd, AuthorityCommand::Attack { .. })
}

impl Worker {
    pub(super) fn queue_cmd(&mut self, prediction: PredictionId, cmd: AuthorityCommand) {
        if self.replace_aim(prediction, &cmd) {
            return;
        }
        if is_swing(&cmd) {
            let stale = self.queued_cmds.iter().position(|(_, c)| is_swing(c));
            if let Some((dropped, _)) = stale.and_then(|i| self.queued_cmds.remove(i)) {
                // 新挥击属于下一批。被替换的旧挥击不再占用当前批次的名额。
                if let Some(batch) = &mut self.batch {
                    if stale.is_some_and(|i| i < batch.writes) {
                        batch.writes -= 1;
                    }
                }
                self.emit(SessionEvent::CommandErr {
                    prediction: dropped,
                    op: None,
                    failure: CommandFailure::NotSent,
                    error: SUPERSEDED.to_owned(),
                    refusal: None,
                });
            }
        }
        self.queued_cmds.push_back((prediction, cmd));
    }

    /// 队首这一条现在能不能发。
    pub(super) fn head_may_go(&self) -> bool {
        self.queued_cmds.front().is_some_and(|(_, cmd)| {
            if is_swing(cmd) {
                self.swings.out < MAX_SWINGS
            } else {
                self.swings.out == 0
            }
        })
    }

    /// 发出一下挥击，不等回复。
    pub(super) fn launch_swing(&mut self, pending: Pending) {
        self.trace_write(mw_optrace::Kind::Sent, &pending);
        self.swings.out += 1;
        let (client, mode, tx) = (self.client.clone(), self.cfg.mode, self.swings.tx.clone());
        tokio::spawn(async move {
            let (op, scope, cmd) = (pending.op, &pending.scope, &pending.cmd);
            let result = match client.submit_command_in(mode, op, scope, cmd).await {
                Ok((_, receipt)) => Ok(CommandOutcome::Applied(receipt)),
                // 服务端在占用操作号之前就拒绝了，没有账可核。
                Err(e) if RequestError::of(&e) == Some(RequestError::StaleDimension) => Err(e),
                // 被拒或回复丢了：核账取结论和原因，不重发。
                Err(e) => match client.query_command_in(mode, op, scope, cmd).await {
                    Ok(CommandOutcome::Unknown) | Err(_) => Err(e),
                    Ok(outcome) => Ok(outcome),
                },
            };
            let _ = tx.send(Swung { pending, result });
        });
    }

    pub(super) async fn land_swing(&mut self, done: Swung) {
        self.swings.out = self.swings.out.saturating_sub(1);
        let Swung { pending, result } = done;
        let err = match result {
            Ok(outcome) => return self.finish(pending, outcome).await,
            Err(err) => err,
        };
        let code = RequestError::of(&err);
        if code == Some(RequestError::StaleDimension) {
            self.recover_dimension(code).await;
            let why = CommandOutcome::NotExecuted(Default::default());
            return self.finish(pending, why).await;
        }
        let stopped = self.stop_on_protocol_error(code);
        self.finish(pending, CommandOutcome::Unknown).await;
        // 服务端回了话的失败（忙、超时）只算这一下不明；没回话的才当断线。
        if !stopped && code.is_none() && self.connected {
            self.enter_reconnect(err.to_string());
        }
    }
}
