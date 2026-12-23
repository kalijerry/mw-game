//! 线程数设置项和滑块位置的换算。

use super::control::thread_slider_max;

pub(super) fn thread_fraction(v: u32) -> f32 {
    ((v.max(1) - 1) as f32 / (thread_slider_max() - 1) as f32).min(1.0)
}

pub(super) fn threads_at(t: f32) -> u32 {
    (1.0 + t * (thread_slider_max() - 1) as f32).round() as u32
}
