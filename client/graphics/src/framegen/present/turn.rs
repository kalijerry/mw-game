//! 主线程请求提交许可后可以先整理命令，准备交给队列时再等。
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};

// 提交许可只在主线程和呈现线程间传递，每次最多有一个请求。
// 两位同时置位表示主线程已直接接手。先请求则沿用通道放行，
// 先出让则由请求原子取走，呈现线程醒来后不能再铺图或发送许可。
const REQUEST: u8 = 1;
const OFFER: u8 = 2;

#[derive(Default)]
pub(super) struct Gate(AtomicU8);

impl Gate {
    pub(super) fn request(&self) -> bool {
        self.0.fetch_or(REQUEST, Ordering::AcqRel) == OFFER
    }

    pub(super) fn waiting(&self) -> bool {
        self.0.load(Ordering::Acquire) == REQUEST
    }

    pub(super) fn clear(&self) {
        self.0.store(0, Ordering::Release);
    }

    pub(super) fn offer(&self) -> bool {
        self.0
            .compare_exchange(0, OFFER, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
    }

    pub(super) fn claimed(&self) -> bool {
        self.0.swap(0, Ordering::AcqRel) == (REQUEST | OFFER)
    }
}

pub(crate) struct PendingTurn<'a> {
    permit: &'a Receiver<()>,
    gate: &'a Gate,
}

impl<'a> PendingTurn<'a> {
    pub(super) fn request(permit: &'a Receiver<()>, gate: &'a Gate) -> Option<Self> {
        match permit.try_recv() {
            // 线程停了的话，下一次取槽会报告原因。
            Ok(()) | Err(TryRecvError::Disconnected) => None,
            Err(TryRecvError::Empty) if gate.request() => None,
            Err(TryRecvError::Empty) => Some(Self { permit, gate }),
        }
    }

    pub(crate) fn wait(self) -> Duration {
        if self.permit.try_recv() != Err(TryRecvError::Empty) {
            return Duration::ZERO;
        }
        let start = Instant::now();
        let _ = self.permit.recv();
        let wait = start.elapsed();
        mw_trace::past("draw.turn_wait", start, start + wait);
        wait
    }
}

impl Drop for PendingTurn<'_> {
    fn drop(&mut self) {
        self.gate.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    #[test]
    fn a_turn_granted_during_finalization_is_consumed_without_waiting() {
        let (pass, permit) = channel();
        let gate = Gate::default();
        let turn = PendingTurn::request(&permit, &gate).unwrap();
        assert!(gate.waiting());
        pass.send(()).unwrap();
        assert_eq!(turn.wait(), Duration::ZERO);
        assert_eq!(permit.try_recv(), Err(TryRecvError::Empty));
        assert!(!gate.waiting());
    }

    #[test]
    fn presenter_disconnect_clears_an_outstanding_request() {
        let (pass, permit) = channel();
        let gate = Gate::default();
        let turn = PendingTurn::request(&permit, &gate).unwrap();
        drop(pass);
        assert_eq!(turn.wait(), Duration::ZERO);
        assert!(!gate.waiting());
        assert!(PendingTurn::request(&permit, &gate).is_none());
    }
}
