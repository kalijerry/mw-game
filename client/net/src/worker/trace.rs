//! 联机线程上的打点：发出、核账和拿到结论。

use super::writes::Pending;
use super::Worker;
use crate::session_trace::{action_of, conclusion};
use crate::SessionEvent;
use mw_optrace::{Event, Kind};

impl Worker {
    pub(super) fn trace_write(&self, kind: Kind, pending: &Pending) {
        if !self.ops.enabled() {
            return;
        }
        let action = action_of(&pending.cmd);
        let mut event = Event::new(kind, pending.prediction.0.get(), action);
        event.op = pending.op.0;
        event.attempt = pending.retries.min(u8::MAX.into()) as u8;
        self.ops.record(event);
    }

    /// 经 `emit` 交给主线程的结论都在这里记，不必在各处分别打点。
    pub(super) fn trace_reply(&self, ev: &SessionEvent) {
        if self.ops.enabled() {
            if let Some(event) = conclusion(Kind::Reply, ev) {
                self.ops.record(event);
            }
        }
    }
}
