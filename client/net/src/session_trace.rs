//! 发出操作，并记下按键、排队和交付这几步（[`crate::optrace`]）。

use crate::worker::{
    attacks::{REAIMED, SUPERSEDED},
    WorkerMsg,
};
use crate::{CommandFailure, NetSession, PredictionId, SessionCmd, SessionEvent};
use mw_network::authority::AuthorityCommand;
use mw_network::authority::{Pull, PullRule};
use mw_optrace::{Action, Button, Event, Kind, OpLog, Outcome, Reject, RULES};
use mw_world::Coord;
use std::num::NonZeroU64;
use std::sync::atomic::Ordering;
use std::sync::Arc;

impl NetSession {
    /// 本局的操作记录。没开 `trace` 特性时什么也不记。
    pub fn ops(&self) -> &Arc<OpLog> {
        &self.ops
    }

    /// 为预测分配本地号再异步入队。入队失败只撤销本次本地预测。
    pub fn send(&self, cmd: SessionCmd) -> Option<PredictionId> {
        self.send_seen(cmd, None)
    }

    /// 同 [`Self::send`]，`target` 是本机此刻看到的目标位置（生物等）；改块类命令不用给。
    pub fn send_seen(&self, cmd: SessionCmd, target: Option<[f64; 3]>) -> Option<PredictionId> {
        let last = self
            .prediction
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1))
            .ok()?;
        let prediction = PredictionId(NonZeroU64::new(last + 1)?);
        // 先记再入队，免得联机线程的「发出」排到前面。
        if self.ops.enabled() {
            self.note_sending(prediction, &cmd, target);
        }
        let at_ms = std::time::UNIX_EPOCH
            .elapsed()
            .map_or(0, |d| d.as_millis() as u64);
        let msg = WorkerMsg::SendCmd(prediction, self.with_sneak(cmd), at_ms);
        self.cmd_tx.send(msg).ok()?;
        self.walk.asked(prediction);
        Some(prediction)
    }

    /// 右键带上此刻是否潜行：位姿走另一条通道，可能比命令晚到。
    fn with_sneak(&self, mut cmd: SessionCmd) -> SessionCmd {
        if let SessionCmd::UseBlock { hand, .. } = &mut cmd {
            if self.pose.borrow().1.is_some_and(|p| p.crouching) {
                *hand |= mw_world::HAND_SNEAK;
            }
        }
        cmd
    }

    fn note_sending(&self, id: PredictionId, cmd: &SessionCmd, target: Option<[f64; 3]>) {
        let (action, button, block) = describe(cmd);
        let mut event = Event::new(Kind::Press, id.0.get(), action);
        event.own = self.pose.borrow().1.map(|pose| pose.feet);
        event.target = target.or_else(|| block.map(|pos| pos.map(|v| v as f64)));
        match button.and_then(|b| self.ops.take_press(b)) {
            Some(at) => self.ops.record_at(event, at),
            None => self.ops.record(event),
        }
        event.kind = Kind::Queued;
        self.ops.record(event);
    }

    /// 走路被服务端拉回：记一条带规则和数值的事件，`own` 是拉回到的位置。
    pub(crate) fn note_pull(&self, why: Pull, own: [f64; 3]) {
        if !self.ops.enabled() {
            return;
        }
        let bump = |n: u64| n.checked_add(1);
        let order = Ordering::Relaxed;
        let Ok(last) = self.prediction.fetch_update(order, order, bump) else {
            return;
        };
        self.ops.record(pulled(last + 1, why, own));
    }

    /// 结论到了主线程。
    pub(crate) fn note_delivered(&self, ev: &SessionEvent) {
        if self.ops.enabled() {
            if let Some(event) = conclusion(Kind::Delivered, ev) {
                self.ops.record(event);
            }
        }
    }
}

fn pulled(trace: u64, why: Pull, own: [f64; 3]) -> Event {
    // 下标对应 `mw_optrace::RULES`。
    let rule = match why.rule {
        PullRule::TooFast => "too_fast",
        PullRule::Blocked => "blocked",
        PullRule::Invalid => "unknown",
    };
    let mut event = Event::new(Kind::Reply, trace, Action::Move);
    event.outcome = Outcome::NotExecuted;
    event.own = Some(own);
    event.reject = Some(Reject {
        rule: RULES.iter().position(|r| *r == rule).unwrap_or(0) as u16,
        actual: why.actual_mm as f64,
        limit: why.limit_mm as f64,
        object: 0,
    });
    event
}

/// 把命令结论事件变成一条追踪事件；其他事件没有。
pub(crate) fn conclusion(kind: Kind, ev: &SessionEvent) -> Option<Event> {
    let (prediction, op, outcome, why) = match ev {
        SessionEvent::CommandAck { prediction, op, .. } => {
            (prediction, Some(*op), Outcome::Applied, None)
        }
        SessionEvent::CommandErr {
            prediction,
            op,
            failure,
            error,
            refusal,
        } => {
            let outcome = match failure {
                _ if error == SUPERSEDED || error == REAIMED => Outcome::Superseded,
                CommandFailure::NotSent => Outcome::NotSent,
                CommandFailure::NotExecuted => Outcome::NotExecuted,
                CommandFailure::Unknown => Outcome::Unknown,
            };
            (prediction, *op, outcome, *refusal)
        }
        _ => return None,
    };
    let mut event = Event::new(kind, prediction.0.get(), Action::Other);
    event.op = op.map_or(0, |op| op.0);
    event.outcome = outcome;
    // 规则编号与 `mw_optrace::RULES` 的下标一致。
    event.reject = why.map(|r| Reject {
        rule: r.rule as u16,
        actual: r.actual as f64,
        limit: r.limit as f64,
        object: r.object,
    });
    Some(event)
}

pub(crate) fn action_of(cmd: &AuthorityCommand) -> Action {
    use AuthorityCommand as C;
    match cmd {
        C::Attack { .. } => Action::Attack,
        C::Shoot { .. } => Action::Shoot,
        C::Break { .. } | C::BreakChain { .. } => Action::Break,
        C::PlaceBlock { .. } => Action::Place,
        _ => Action::Other,
    }
}

/// 操作种类、由哪个键产生、改的是哪一格。
fn describe(cmd: &SessionCmd) -> (Action, Option<Button>, Option<[Coord; 3]>) {
    use Button::{Primary, Secondary};
    use SessionCmd as C;
    match cmd {
        C::Attack { .. } => (Action::Attack, Some(Primary), None),
        C::Shoot { .. } => (Action::Shoot, None, None),
        // 挖掘要按住一阵，按下的时刻不算进这次操作。
        C::BreakBlock { pos } | C::BreakChain { pos } => (Action::Break, None, Some(*pos)),
        C::PlaceBlock { pos, .. } => (Action::Place, Some(Secondary), Some(*pos)),
        C::UseBlock { pos, .. } => (Action::Place, Some(Secondary), Some(*pos)),
        C::Interact { pos } => (Action::Use, Some(Secondary), Some(*pos)),
        C::Door { lower } => (Action::Use, Some(Secondary), Some(*lower)),
        C::Sleep { bed } => (Action::Use, Some(Secondary), Some(*bed)),
        C::Factory { pos, .. } => (Action::Use, Some(Secondary), Some(*pos)),
        C::Eat { .. } | C::FeedHound { .. } | C::TendAnimal { .. } => {
            (Action::Use, Some(Secondary), None)
        }
        C::Inv { .. }
        | C::Container { .. }
        | C::Pickup { .. }
        | C::Craft { .. }
        | C::FillGrid { .. }
        | C::ChainCraft(_)
        | C::GridClear
        | C::Throw { .. }
        | C::Palette { .. }
        | C::PickBlock { .. }
        | C::Vault { .. }
        | C::Enchant(_) => (Action::Inventory, None, None),
        _ => (Action::Other, None, None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pulled_walk_is_recorded_with_its_rule_and_numbers() {
        let why = Pull {
            rule: PullRule::TooFast,
            actual_mm: 9_000,
            limit_mm: 7_700,
        };
        let event = pulled(3, why, [1.0, 2.0, 3.0]);
        let reject = event.reject.expect("带原因");
        assert_eq!(RULES[usize::from(reject.rule)], "too_fast");
        assert_eq!((reject.actual, reject.limit), (9_000.0, 7_700.0));
        assert_eq!(event.action, Action::Move);
    }
}
