//! 一张真实帧和跟随它的生成帧。铺完就放行下一次提交，送完才归还画面。
use super::{Pair, Shared, Window, PEEK};
use std::sync::atomic::Ordering;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};
use wgpu::SurfaceTexture;

/// 等到最后这一小段改成忙等，避开系统计时的粗糙。
const SPIN: Duration = Duration::from_micros(1500);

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
        if self.turn.is_some() && self.shared.waiting.load(Ordering::Relaxed) {
            self.release();
        }
    }

    pub(super) fn show(
        &mut self,
        window: &Window,
        pair: &Pair,
        last: Option<Instant>,
    ) -> Result<Option<Instant>, String> {
        let Some(real) = window.lay(&pair.real)? else {
            self.shared.reset_gaps();
            return Ok(None);
        };
        {
            let _guard = crate::upscale::present_guard();
            real.present();
        }
        self.shared.real.fetch_add(1, Ordering::Relaxed);
        let Some(((image, after), rest)) = pair.extra.split_first() else {
            return Ok(None);
        };
        let Some(first) = window.lay(image)? else {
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
            self.release_if_waiting();
            if self.turn.is_none() {
                self.shared.reset_gaps();
                return Ok(None);
            }
            // 上一张已经送出，任何时刻只持有一张窗口贴图。
            let Some(frame) = window.lay(image)? else {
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
                let sleep = rest - SPIN;
                // 尚未放行时短睡，及时响应主线程。单张和最后一张仍只需睡一次。
                std::thread::sleep(if self.turn.is_some() {
                    sleep.min(PEEK)
                } else {
                    sleep
                });
            } else {
                std::hint::spin_loop();
            }
        }
        {
            let _guard = crate::upscale::present_guard();
            frame.present();
        }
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
}
