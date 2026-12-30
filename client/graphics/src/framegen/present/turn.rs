//! 主线程请求提交许可后可以先整理命令，准备交给队列时再等。
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::thread::Thread;
use std::time::{Duration, Instant};

pub(crate) struct PendingTurn<'a> {
    permit: &'a Receiver<()>,
    waiting: &'a AtomicBool,
}

impl<'a> PendingTurn<'a> {
    pub(super) fn request(
        permit: &'a Receiver<()>,
        waiting: &'a AtomicBool,
        presenter: &Thread,
    ) -> Option<Self> {
        match permit.try_recv() {
            // 线程停了的话，下一次取槽会报告原因。
            Ok(()) | Err(TryRecvError::Disconnected) => None,
            Err(TryRecvError::Empty) => {
                waiting.store(true, Ordering::Release);
                presenter.unpark();
                Some(Self { permit, waiting })
            }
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
        self.waiting.store(false, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;
    use std::thread;

    #[test]
    fn a_turn_granted_during_finalization_is_consumed_without_waiting() {
        let (pass, permit) = channel();
        let (done, finished) = channel();
        let presenter = thread::spawn(move || finished.recv().unwrap());
        let waiting = AtomicBool::new(false);
        let turn = PendingTurn::request(&permit, &waiting, presenter.thread()).unwrap();
        assert!(waiting.load(Ordering::Acquire));
        pass.send(()).unwrap();
        assert_eq!(turn.wait(), Duration::ZERO);
        assert_eq!(permit.try_recv(), Err(TryRecvError::Empty));
        assert!(!waiting.load(Ordering::Acquire));
        done.send(()).unwrap();
        presenter.join().unwrap();
    }

    #[test]
    fn presenter_disconnect_clears_an_outstanding_request() {
        let (pass, permit) = channel();
        let (done, finished) = channel();
        let presenter = thread::spawn(move || finished.recv().unwrap());
        let waiting = AtomicBool::new(false);
        let turn = PendingTurn::request(&permit, &waiting, presenter.thread()).unwrap();
        drop(pass);
        assert_eq!(turn.wait(), Duration::ZERO);
        assert!(!waiting.load(Ordering::Acquire));
        assert!(PendingTurn::request(&permit, &waiting, presenter.thread()).is_none());
        done.send(()).unwrap();
        presenter.join().unwrap();
    }
}
