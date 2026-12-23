//! 总线按帧全声道联动限幅器：同一采样帧内所有声道共享同一增益包络，
//! 超过上限立刻压低、之后按帧平滑放开，避免声像漂移且任何叠加都不会削波。

use rodio::Source;
use std::time::Duration;

/// 输出峰值上限。
const CEILING: f32 = 0.95;
/// 每一帧增益向 1 回升的比例，约几百毫秒放开。
const RELEASE: f32 = 0.000_06;

/// 按采样帧联动限幅的音频源包装器。
pub struct Limiter<S> {
    input: S,
    channels: usize,
    gain: f32,
    frame: Vec<f32>,
    cursor: usize,
}

impl<S: Source> Limiter<S> {
    /// 以输入音频源自身声道数构建联动限幅器。
    pub fn new(input: S) -> Self {
        let channels = input.channels();
        Self::with_channels(input, channels)
    }
}

impl<S> Limiter<S> {
    /// 以显式声道数构建联动限幅器（用于多声道交织流或离线测试）。
    pub fn with_channels(input: S, channels: u16) -> Self {
        let ch = channels.max(1) as usize;
        Self {
            input,
            channels: ch,
            gain: 1.0,
            frame: Vec::with_capacity(ch),
            cursor: 0,
        }
    }
}

impl<S: Iterator<Item = f32>> Iterator for Limiter<S> {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if self.cursor >= self.frame.len() {
            self.frame.clear();
            let mut peak = 0.0f32;
            for _ in 0..self.channels {
                match self.input.next() {
                    Some(x) => {
                        let v = if x.is_finite() { x } else { 0.0 };
                        let a = v.abs();
                        if a > peak {
                            peak = a;
                        }
                        self.frame.push(v);
                    }
                    None => break,
                }
            }
            if self.frame.is_empty() {
                return None;
            }
            self.gain += (1.0 - self.gain) * RELEASE;
            if peak * self.gain > CEILING {
                self.gain = CEILING / peak;
            }
            for s in &mut self.frame {
                *s *= self.gain;
            }
            self.cursor = 0;
        }
        let out = self.frame[self.cursor];
        self.cursor += 1;
        Some(out)
    }
}

impl<S: Source> Source for Limiter<S> {
    fn current_span_len(&self) -> Option<usize> {
        self.input.current_span_len()
    }

    fn channels(&self) -> u16 {
        self.input.channels()
    }

    fn sample_rate(&self) -> u32 {
        self.input.sample_rate()
    }

    fn total_duration(&self) -> Option<Duration> {
        self.input.total_duration()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pile_of_loud_sounds_never_clips_and_quiet_ones_pass_through() {
        let loud = std::iter::repeat_n(8.0f32, 1000).chain(std::iter::repeat_n(-20.0, 1000));
        assert!(Limiter::with_channels(loud, 1).all(|s| s.abs() <= CEILING + 1e-4));
        let quiet: Vec<f32> = Limiter::with_channels([0.1f32, -0.2, 0.3].into_iter(), 1).collect();
        assert_eq!(quiet, [0.1, -0.2, 0.3]);
    }
}
