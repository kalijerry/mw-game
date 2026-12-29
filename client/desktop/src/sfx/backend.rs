//! 音频输出后端包装：在支持热回退与限频重连的声卡后端与通用 `Backend` 之间分派，
//! 并托管代理旁路采集的异常检测器与空间线索换算辅助。

use super::anomaly::AudioContext;
use super::tap::{self, TapHandle};
use mw_audio::{Backend, Channel, Cue, Mixer, Play, Space};
use mw_playtest::{AudioChannel, AudioDistanceBand};

/// 不出声的后端。
pub struct Silent;

impl Backend for Silent {
    fn play(&mut self, _: &Play) {}
}

enum RawBackend {
    Device(Box<mw_audio_out::FallbackSpeaker>),
    Custom(Box<dyn Backend>),
}

use std::collections::VecDeque;

const MAX_CAPTURED_PLAYS: usize = 32;

/// 桌面音频后端包装：保留设备查询、切换、限频重连与通知语义，并可选挂载旁路采集。
pub(super) struct AudioBackend {
    inner: RawBackend,
    tap: Option<TapHandle>,
    played: VecDeque<Play>,
}

impl AudioBackend {
    fn wrap(inner: RawBackend, env_muted: bool) -> Self {
        let tap = tap::global_if_active();
        if env_muted {
            if let Some(t) = &tap {
                t.set_muted_by_env(true);
            }
        }
        Self {
            inner,
            tap,
            played: VecDeque::new(),
        }
    }

    pub(super) fn take_played(&mut self) -> Vec<Play> {
        self.played.drain(..).collect()
    }

    pub(super) fn device(s: Box<mw_audio_out::FallbackSpeaker>) -> Self {
        Self::wrap(RawBackend::Device(s), false)
    }
    pub(super) fn custom(b: Box<dyn Backend>) -> Self {
        Self::wrap(RawBackend::Custom(b), false)
    }
    pub(super) fn muted(b: Box<dyn Backend>) -> Self {
        Self::wrap(RawBackend::Custom(b), true)
    }

    pub(super) fn current_device(&self) -> Option<&str> {
        match &self.inner {
            RawBackend::Device(s) => s.current_device(),
            RawBackend::Custom(_) => None,
        }
    }

    pub(super) fn switch_device(&mut self, device: Option<&str>) -> Result<(), String> {
        match &mut self.inner {
            RawBackend::Device(s) => s.switch_device(device),
            RawBackend::Custom(_) => Ok(()),
        }
    }

    pub(super) fn poll_reconnect(&mut self) -> bool {
        match &mut self.inner {
            RawBackend::Device(s) => s.poll_reconnect(),
            RawBackend::Custom(_) => false,
        }
    }

    pub(super) fn note_cue(&self, mixer: &Mixer, cue: Cue, played: bool) {
        if !played {
            if let Some(t) = &self.tap {
                t.record_dropped(mixer, cue);
            }
        }
    }

    pub(super) fn set_context(&self, context: AudioContext) {
        if let Some(t) = &self.tap {
            t.set_context(context);
        }
    }

    pub(super) fn advance_ms(&self, dt_ms: u32, mixer: &Mixer) {
        if let Some(t) = &self.tap {
            t.advance_ms(dt_ms, mixer);
        }
    }

    pub(super) fn advance_expected(&self, dt_ms: u32, mixer: &Mixer, expected: bool) {
        let ctx = if expected {
            AudioContext::ActiveExpected
        } else {
            AudioContext::Idle
        };
        self.set_context(ctx);
        self.advance_ms(dt_ms, mixer);
    }

    #[cfg(test)]
    pub(super) fn set_tap_for_test(&mut self, tap: TapHandle) {
        self.tap = Some(tap);
    }
}

impl Backend for AudioBackend {
    fn play(&mut self, play: &Play) {
        if let Some(t) = &self.tap {
            t.record_play(play);
        }
        if self.played.len() >= MAX_CAPTURED_PLAYS {
            self.played.pop_front();
        }
        self.played.push_back(play.clone());
        match &mut self.inner {
            RawBackend::Device(s) => s.play(play),
            RawBackend::Custom(b) => b.play(play),
        }
    }

    fn take_notice(&mut self) -> Option<String> {
        match &mut self.inner {
            RawBackend::Device(s) => s.take_notice(),
            RawBackend::Custom(b) => b.take_notice(),
        }
    }

    fn start_music(
        &mut self,
        id: &str,
        track: u8,
        offset_ms: u64,
        gain: f32,
        pan: f32,
        cutoff_hz: Option<f32>,
    ) {
        match &mut self.inner {
            RawBackend::Device(s) => s.start_music(id, track, offset_ms, gain, pan, cutoff_hz),
            RawBackend::Custom(b) => b.start_music(id, track, offset_ms, gain, pan, cutoff_hz),
        }
    }

    fn update_music(&mut self, gain: f32, pan: f32, cutoff_hz: Option<f32>) {
        match &mut self.inner {
            RawBackend::Device(s) => s.update_music(gain, pan, cutoff_hz),
            RawBackend::Custom(b) => b.update_music(gain, pan, cutoff_hz),
        }
    }

    fn stop_music(&mut self) {
        match &mut self.inner {
            RawBackend::Device(s) => s.stop_music(),
            RawBackend::Custom(b) => b.stop_music(),
        }
    }
}

/// 将 `mw-audio` 六通道映射为 `mw-playtest` 通用音频频道。
pub fn map_channel(ch: Channel) -> AudioChannel {
    match ch {
        Channel::Music => AudioChannel::Music,
        Channel::Ambient => AudioChannel::Ambience,
        Channel::Ui => AudioChannel::Ui,
        _ => AudioChannel::Sfx,
    }
}

/// 将局部方向 `[right, up, front]` 换算为水平相对方位角（度，`-180..=180`，正前方为 `0`）。
pub fn azimuth_deg_from_space(s: &Space) -> f32 {
    let [r, _, f] = s.dir;
    if !s.positioned || !r.is_finite() || !f.is_finite() || (r == 0.0 && f == 0.0) {
        return 0.0;
    }
    let d = r.atan2(f).to_degrees();
    if d.is_finite() {
        d.clamp(-180.0, 180.0)
    } else {
        0.0
    }
}

/// 将混音空间距离（格）映射为玩家可见距离分档。
pub fn distance_band_from_space(s: &Space) -> AudioDistanceBand {
    band_of_distance(if s.positioned { s.distance } else { 0.0 })
}

pub(super) fn distance_band_between(a: Option<[f64; 3]>, l: Option<[f64; 3]>) -> AudioDistanceBand {
    let d = a.zip(l).map_or(0.0, |(a, l)| {
        (a[0] - l[0]).hypot(a[2] - l[2]).hypot(a[1] - l[1])
    });
    band_of_distance(d as f32)
}

fn band_of_distance(d: f32) -> AudioDistanceBand {
    match d {
        x if !x.is_finite() || !(0.0..=48.0).contains(&x) => AudioDistanceBand::OutOfRange,
        x if x <= 6.0 => AudioDistanceBand::Near,
        x if x <= 20.0 => AudioDistanceBand::Mid,
        _ => AudioDistanceBand::Far,
    }
}
