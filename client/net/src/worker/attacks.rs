//! 排队命令里的挥击只留最新一次。
//!
//! 写操作一次只有一条在途，往返比挥击间隔长时，攻击会越排越多、越打越晚。还没发出的旧挥击
//! 直接按“没发出”结掉，只发玩家最后那一下。

use super::Worker;
use crate::{CommandFailure, PredictionId, SessionEvent};
use mw_network::authority::AuthorityCommand;

/// 被顶掉的挥击带的说明，操作追踪靠它和真正的发送失败分开。
pub(crate) const SUPERSEDED: &str = "superseded by a newer swing";

impl Worker {
    pub(super) fn queue_cmd(&mut self, prediction: PredictionId, cmd: AuthorityCommand) {
        if matches!(cmd, AuthorityCommand::Attack { .. }) {
            let stale = self
                .queued_cmds
                .iter()
                .position(|(_, c)| matches!(c, AuthorityCommand::Attack { .. }));
            if let Some((dropped, _)) = stale.and_then(|i| self.queued_cmds.remove(i)) {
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
}
