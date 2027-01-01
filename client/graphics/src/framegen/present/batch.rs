//! 一张真实帧和跟随它的生成帧。铺完就放行下一次提交，送完才归还画面。
use super::timing::{Delivered, Schedule};
use super::{Pair, Shared, Window};
use std::sync::atomic::Ordering;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};
use wgpu::SurfaceTexture;

/// 等到最后这一小段改成忙等，避开系统计时的粗糙。
const SPIN: Duration = Duration::from_micros(1500);

#[derive(Clone, Copy)]
pub(super) struct FrameKind {
    pub(super) acquire: &'static str,
    pub(super) submit: &'static str,
    present: &'static str,
}

impl FrameKind {
    const REAL: Self = Self {
        acquire: "framegen.real.surface_acquire",
        submit: "framegen.real.submit",
        present: "framegen.real.present",
    };
    const GENERATED: Self = Self {
        acquire: "framegen.generated.surface_acquire",
        submit: "framegen.generated.submit",
        present: "framegen.generated.present",
    };

    fn present(self, frame: SurfaceTexture) {
        let _guard = super::present_guard();
        let _span = mw_trace::Span::named(self.present);
        frame.present();
    }
}

pub(super) struct Batch<'a> {
    slot: usize,
    shared: &'a Shared,
    turn: Option<&'a Sender<()>>,
    done: &'a Sender<usize>,
}

impl<'a> Batch<'a> {
    pub(super) fn new(
        slot: usize,
        shared: &'a Shared,
        turn: &'a Sender<()>,
        done: &'a Sender<usize>,
    ) -> Self {
        Self {
            slot,
            shared,
            turn: Some(turn),
            done,
        }
    }

    fn release(&mut self) {
        if let Some(turn) = self.turn.take() {
            let _ = turn.send(());
        }
    }

    /// 主线程已经录完下一帧时，保留这张已铺好的画面，省掉后面几张。
    pub(super) fn release_if_waiting(&mut self) {
        if self.turn.is_some() && self.shared.gate.waiting() {
            self.release();
        }
    }

    /// 一旦放行下一真实帧，本批就不能再向同一队列追加铺图命令。
    fn can_lay_next(&mut self) -> bool {
        self.release_if_waiting();
        self.turn.is_some()
    }

    pub(super) fn show(
        &mut self,
        window: &Window,
        pair: &Pair,
        last: Option<Delivered>,
    ) -> Result<Option<Delivered>, String> {
        let Some(real) = window.lay(&pair.real, FrameKind::REAL)? else {
            self.shared.reset_gaps();
            return Ok(None);
        };
        FrameKind::REAL.present(real);
        let real_sent = Instant::now();
        self.shared.real.fetch_add(1, Ordering::Relaxed);
        let Some(((image, after), rest)) = pair.extra.split_first() else {
            return Ok(None);
        };
        // 只登记真实帧的完成时刻，首张生成帧获取窗口和铺图的时间不能算进去。
        let drawn = window.drawn();
        let plan = Schedule::new(real_sent, *after, pair.extra.len(), last.as_ref());
        let Some(first) = window.lay(image, FrameKind::GENERATED)? else {
            self.shared.reset_gaps();
            return Ok(None);
        };
        if rest.is_empty() {
            self.release();
        }
        let at = window.wait_drawn(&drawn, self);
        let first = self.present(first, plan.first_due(at));
        let mut sent = first;
        if let Some(last) = last {
            self.shared.note(1, at.saturating_duration_since(last.last));
        }
        self.shared.note(0, sent.duration_since(at));

        for (index, (image, after)) in rest.iter().enumerate() {
            if !self.can_lay_next() {
                self.shared.reset_gaps();
                return Ok(None);
            }
            let due = plan.due(*after);
            if !plan.useful(due, sent, Instant::now()) {
                continue;
            }
            // 上一张已经送出，任何时刻只持有一张窗口贴图。
            let Some(frame) = window.lay(image, FrameKind::GENERATED)? else {
                self.shared.reset_gaps();
                return Ok(None);
            };
            if index + 1 == rest.len() {
                self.release();
            }
            sent = self.present(frame, due);
        }
        Ok(Some(plan.finish(first, sent)))
    }

    /// 睡眠时主线程可直接取得许可，不需要等呈现线程醒来。
    fn offer_turn(&mut self) {
        if self.turn.is_some() && !self.shared.gate.offer() {
            // 主线程先请求，正在等通道放行。
            self.release();
        }
    }

    fn reclaim_turn(&mut self) {
        if self.turn.is_some() && self.shared.gate.claimed() {
            // 主线程睡眠期间已取走许可，不能再向通道发送一次。
            self.turn = None;
        }
    }

    fn present(&mut self, frame: SurfaceTexture, due: Instant) -> Instant {
        while let Some(rest) = due.checked_duration_since(Instant::now()) {
            self.release_if_waiting();
            if rest <= SPIN {
                std::hint::spin_loop();
            } else {
                self.offer_turn();
                std::thread::sleep(rest - SPIN);
                self.reclaim_turn();
            }
        }
        // 已超过目标时刻时也检查一次，别把本可提交的真实帧卡在呈现调用后面。
        self.release_if_waiting();
        FrameKind::GENERATED.present(frame);
        let sent = Instant::now();
        self.shared.generated.fetch_add(1, Ordering::Relaxed);
        sent
    }
}

impl Drop for Batch<'_> {
    fn drop(&mut self) {
        // 没有生成帧、窗口暂不可用或提前退出也各通知一次。
        self.release();
        let _ = self.done.send(self.slot);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    #[test]
    fn sleeping_handoff_never_delays_or_duplicates_a_permit() {
        use super::super::PendingTurn;

        let shared = Shared::default();
        let (turn, pass) = channel();
        let (done, free) = channel();
        // 请求到达时，呈现线程即将睡眠、已经睡眠或已经收回许可。
        for when in 0..3 {
            let mut batch = Batch::new(when, &shared, &turn, &done);
            if when != 0 {
                batch.offer_turn();
            }
            if when == 2 {
                batch.reclaim_turn();
            }
            let pending = PendingTurn::request(&pass, &shared.gate);
            assert_eq!(pending.is_none(), when == 1);
            if when == 0 {
                batch.offer_turn();
            }
            if when != 2 {
                batch.reclaim_turn();
            }
            assert!(!batch.can_lay_next());
            if let Some(pending) = pending {
                assert_eq!(pending.wait(), Duration::ZERO);
            }
            assert!(free.try_recv().is_err());
            drop(batch);
            assert_eq!(free.try_recv(), Ok(when));
            assert!(free.try_recv().is_err());
            assert!(pass.try_recv().is_err());
        }
    }

    #[test]
    fn release_before_last_present_and_early_exit_return_each_permit_once() {
        let shared = Shared::default();
        let (turn, pass) = channel();
        let (done, free) = channel();
        for slot in 0..3 {
            let mut batch = Batch::new(slot, &shared, &turn, &done);
            batch.release_if_waiting();
            assert!(pass.try_recv().is_err());
            match slot {
                0 => batch.release(),
                1 => {
                    assert!(!shared.gate.request());
                    batch.release_if_waiting();
                    shared.gate.clear();
                }
                _ => {}
            }
            if slot < 2 {
                assert_eq!(pass.try_recv(), Ok(()));
            }
            assert!(free.try_recv().is_err());
            drop(batch);
            if slot == 2 {
                assert_eq!(pass.try_recv(), Ok(()));
            }
            assert_eq!(free.try_recv(), Ok(slot));
            assert!(pass.try_recv().is_err());
            assert!(free.try_recv().is_err());
        }
    }

    #[test]
    fn releasing_during_a_generated_frame_permanently_closes_the_batch() {
        let shared = Shared::default();
        let (turn, pass) = channel();
        let (done, free) = channel();
        // 第二张或第三张生成帧尚未铺图时，下一真实帧请求提交。
        for laid in 1..=2 {
            let mut batch = Batch::new(laid - 1, &shared, &turn, &done);
            for _ in 1..laid {
                assert!(batch.can_lay_next());
            }
            shared.waiting.store(true, Ordering::Release);
            assert!(!batch.can_lay_next());
            assert_eq!(pass.try_recv(), Ok(()));
            shared.waiting.store(false, Ordering::Release);
            // 主线程已消费许可，旧批次仍不能恢复铺图，也不能提前复用贴图。
            assert!(!batch.can_lay_next());
            assert!(free.try_recv().is_err());
            drop(batch);
            assert_eq!(free.try_recv(), Ok(laid - 1));
            assert!(free.try_recv().is_err());
            assert!(pass.try_recv().is_err());
        }
    }
}
