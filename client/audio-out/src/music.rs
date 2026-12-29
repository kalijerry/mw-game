//! 可停止、可跳秒、支持实时 3D 左右声像与水下低通的唱片机空间音乐源。

use mw_audio::synth;
use rodio::Source;
use std::sync::{
    atomic::{AtomicBool, AtomicU32, Ordering},
    Arc,
};
use std::time::Duration;

/// 共享给主线程的实时播放控制句柄。
pub(crate) struct MusicHandle {
    left: AtomicU32,
    right: AtomicU32,
    cutoff_hz: AtomicU32,
    stop: AtomicBool,
}

impl MusicHandle {
    pub(crate) fn new(gain: f32, pan: f32, cutoff_hz: Option<f32>) -> Arc<Self> {
        let h = Arc::new(Self {
            left: AtomicU32::new(0),
            right: AtomicU32::new(0),
            cutoff_hz: AtomicU32::new(0),
            stop: AtomicBool::new(false),
        });
        h.update(gain, pan, cutoff_hz);
        h
    }

    pub(crate) fn update(&self, gain: f32, pan: f32, cutoff_hz: Option<f32>) {
        let g = gain.clamp(0.0, 1.0);
        let p = pan.clamp(-1.0, 1.0);
        // 等功率左右声像。
        let theta = (p + 1.0) * 0.25 * std::f32::consts::PI;
        let l = g * theta.cos();
        let r = g * theta.sin();
        self.left.store(l.to_bits(), Ordering::Relaxed);
        self.right.store(r.to_bits(), Ordering::Relaxed);
        self.cutoff_hz.store(
            cutoff_hz.unwrap_or(0.0).max(0.0).to_bits(),
            Ordering::Relaxed,
        );
    }

    pub(crate) fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// 实时把单声道唱片波形输出为立体声并响应 [`MusicHandle`] 控制。
pub(crate) struct SpatialMusic {
    clip: Arc<synth::Clip>,
    idx: usize,
    emit_right: bool,
    cur_l: f32,
    cur_r: f32,
    lp_l: f32,
    lp_r: f32,
    handle: Arc<MusicHandle>,
}

impl SpatialMusic {
    pub(crate) fn new(clip: Arc<synth::Clip>, offset_ms: u64, handle: Arc<MusicHandle>) -> Self {
        let start = ((offset_ms.saturating_mul(u64::from(clip.rate))) / 1000) as usize;
        Self {
            idx: start.min(clip.samples.len()),
            clip,
            emit_right: false,
            cur_l: 0.0,
            cur_r: 0.0,
            lp_l: 0.0,
            lp_r: 0.0,
            handle,
        }
    }
}

impl Iterator for SpatialMusic {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if self.handle.stop.load(Ordering::Relaxed) {
            return None;
        }
        if !self.emit_right {
            let sample = *self.clip.samples.get(self.idx)?;
            let gl = f32::from_bits(self.handle.left.load(Ordering::Relaxed));
            let gr = f32::from_bits(self.handle.right.load(Ordering::Relaxed));
            let cutoff = f32::from_bits(self.handle.cutoff_hz.load(Ordering::Relaxed));
            let (l, r) = if cutoff > 10.0 {
                let dt = 1.0 / self.clip.rate as f32;
                let rc = 1.0 / (std::f32::consts::TAU * cutoff);
                let alpha = (dt / (rc + dt)).clamp(0.01, 1.0);
                self.lp_l += alpha * (sample * gl - self.lp_l);
                self.lp_r += alpha * (sample * gr - self.lp_r);
                (self.lp_l, self.lp_r)
            } else {
                (sample * gl, sample * gr)
            };
            self.cur_l = l;
            self.cur_r = r;
            self.emit_right = true;
            Some(self.cur_l)
        } else {
            self.emit_right = false;
            self.idx += 1;
            Some(self.cur_r)
        }
    }
}

impl Source for SpatialMusic {
    fn current_span_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> u16 {
        2
    }

    fn sample_rate(&self) -> u32 {
        self.clip.rate
    }

    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spatial_music_seeks_pans_and_stops_immediately() {
        let clip = Arc::new(synth::Clip {
            rate: 1_000,
            samples: vec![1.0; 2_000],
        });
        let handle = MusicHandle::new(1.0, 1.0, None);
        let mut src = SpatialMusic::new(clip, 1_500, Arc::clone(&handle));
        let (l, r) = (src.next().unwrap(), src.next().unwrap());
        assert!(
            l.abs() < 1e-4 && (r - 1.0).abs() < 1e-4,
            "全右声像 ({l}, {r})"
        );

        handle.update(0.5, -1.0, Some(100.0));
        let (l2, r2) = (src.next().unwrap(), src.next().unwrap());
        assert!(
            l2 > 0.0 && l2 < 0.5 && r2.abs() < 1e-4,
            "低通左声像 ({l2}, {r2})"
        );

        handle.stop();
        assert_eq!(src.next(), None);
    }
}
