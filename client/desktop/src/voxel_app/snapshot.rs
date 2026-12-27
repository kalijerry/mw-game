//! 帧耗时与显示间隔的采样，供 HUD 的帧率与帧时读数。世界推进与绘制都在调用线程上依次完成。

use super::Play;
use crate::probe;
use mw_play::FrameOutput;
use mw_player::FrameInput;
use std::time::Instant;

impl Play {
    /// 推进一帧世界：先把设置栏的文字指令送到远端，再同步推进并返回本帧结果。
    pub(super) fn update_frame(&mut self, input: &FrameInput, dt: f32) -> FrameOutput {
        let dt = self.overlay.time_hold.dt(dt);
        self.overlay.time_hold.hosted = self.host.is_some();
        for line in self.overlay.time_hold.take_lines() {
            if let Some(session) = &self.net {
                session.send_server_command(line);
            }
        }
        let stream = probe::stream_start(&self.game);
        let start = Instant::now();
        let out = probe::timed("update", || self.vui.frame(&mut self.game, input, dt));
        probe::step_times(self.game.step_times(), start.elapsed());
        probe::stream_end(&self.game, stream);
        out
    }
}

/// 每帧记录工作量与显示间隔，间隔与工作量都做指数平滑。
#[derive(Default)]
pub(super) struct Display {
    last: Option<Instant>,
    interval: f32,
    work_ms: f32,
    pub frame_ms: f32,
}

impl Display {
    /// 累计本帧从 `start` 到 `end` 的工作量，并把它采样进平滑值。
    pub(super) fn record(&mut self, start: Instant, end: Instant) {
        self.work_ms += (end - start).as_secs_f32() * 1000.;
        self.frame_ms += (std::mem::take(&mut self.work_ms) - self.frame_ms) * 0.05;
        if let Some(last) = self.last.replace(end) {
            let dt = (end - last).as_secs_f32();
            if self.interval == 0. {
                self.interval = dt;
            } else {
                self.interval += (dt - self.interval) * 0.1;
            }
        }
    }

    pub(super) fn fps(&self) -> f32 {
        if self.interval > 0. {
            self.interval.recip()
        } else {
            0.
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn frame_work_and_interval_are_sampled() {
        let now = Instant::now();
        let at = |ms| now + Duration::from_millis(ms);
        let mut display = Display::default();
        display.record(now, at(1));
        assert_eq!(display.fps(), 0.);
        display.record(at(19), at(20));
        assert!((display.fps() - 1000. / 19.).abs() < 0.01);
        assert!((display.frame_ms - 0.0975).abs() < 0.001);
    }
}
