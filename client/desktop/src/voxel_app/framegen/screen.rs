//! 窗口所在屏幕的刷新率：开垂直同步时，生成帧只填它剩下的空位。

use std::time::{Duration, Instant};
use winit::window::Window;

/// 隔这么久重新问一次屏幕刷新率（窗口可能被拖到另一块屏幕）。
const ASK: Duration = Duration::from_secs(2);

#[derive(Default)]
pub struct Screen {
    asked: Option<Instant>,
    hz: Option<u32>,
}

impl Screen {
    /// 窗口所在屏幕每秒刷新多少次；系统不说就是 `None`。
    pub fn hz(&mut self, window: &Window) -> Option<u32> {
        if self.asked.is_none_or(|at| at.elapsed() >= ASK) {
            self.asked = Some(Instant::now());
            let monitor = window.current_monitor();
            let rate = monitor.and_then(|m| m.refresh_rate_millihertz());
            self.hz = rate.map(|mhz| (mhz + 500) / 1000).filter(|&hz| hz > 0);
        }
        self.hz
    }
}
