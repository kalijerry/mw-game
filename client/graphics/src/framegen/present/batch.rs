//! 一张真实帧和跟随它的生成帧。铺完就放行下一次提交，送完才归还画面。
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
        if self.turn.is_some() && self.shared.waiting.load(Ordering::Acquire) {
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
        last: Option<Instant>,
    ) -> Result<Option<Instant>, String> {
        let Some(real) = window.lay(&pair.real, FrameKind::REAL)? else {
            self.shared.reset_gaps();
            return Ok(None);
        };
        FrameKind::REAL.present(real);
        self.shared.real.fetch_add(1, Ordering::Relaxed);
        let Some(((image, after), rest)) = pair.extra.split_first() else {
            return Ok(None);
        };
        let Some(first) = window.lay(image, FrameKind::GENERATED)? else {
            self.shared.reset_gaps();
            return Ok(None);
        };
        // 和单张时一样，在放行主线程前登记，避免把下一帧的绘制也算进去。
        let drawn = window.drawn();
        if rest.is_empty() {
            self.release();
        }
        let at = window.wait_drawn(&drawn, self);
        let mut sent = self.present(first, at + *after);
        if let Some(last) = last {
            self.shared.note(1, at.saturating_duration_since(last));
        }
        self.shared.note(0, sent.duration_since(at));

        for (index, (image, after)) in rest.iter().enumerate() {
            if !self.can_lay_next() {
                self.shared.reset_gaps();
                return Ok(None);
            }
            // 上一张已经送出，任何时刻只持有一张窗口贴图。
            let Some(frame) = window.lay(image, FrameKind::GENERATED)? else {
                self.shared.reset_gaps();
                return Ok(None);
            };
            if index + 1 == rest.len() {
                self.release();
            }
            sent = self.present(frame, at + *after);
        }
        Ok(Some(sent))
    }

    fn present(&mut self, frame: SurfaceTexture, due: Instant) -> Instant {
        while let Some(rest) = due.checked_duration_since(Instant::now()) {
            self.release_if_waiting();
            if rest > SPIN {
                // 主线程请求提交时唤醒，检查请求后仍按原定时刻送出已铺的画面。
                std::thread::park_timeout(rest - SPIN);
            } else {
                std::hint::spin_loop();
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
                    shared.waiting.store(true, Ordering::Relaxed);
                    batch.release_if_waiting();
                    shared.waiting.store(false, Ordering::Relaxed);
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
