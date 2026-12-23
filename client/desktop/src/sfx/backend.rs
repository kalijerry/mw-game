//! 音频输出后端包装：在支持热回退与限频重连的声卡后端与通用 `Backend` 之间分派，
//! 并托管代理旁路采集的异常检测器与空间线索换算辅助。

use super::tap::{self, TapHandle};
use mw_audio::{Backend, Channel, Cue, Mixer, Play, Space};
use mw_playtest::{AnomalyKind, AudioChannel, AudioDistanceBand, Severity};
use serde_json::{json, Value};
use std::collections::{BTreeSet, VecDeque};

/// 默认异常环形缓冲容量。
pub const DEFAULT_ANOMALY_CAPACITY: usize = 128;
/// 持续静音告警阈值（毫秒）。
pub const SUSTAINED_SILENCE_MS: u64 = 15_000;
/// 丢弃激增统计窗口（毫秒）。
pub const DROP_WINDOW_MS: u64 = 2_000;
/// 窗口内丢弃达到该数量时报告异常。
pub const DROP_BURST_THRESHOLD: u32 = 8;
/// 削波判定增益阈值。
pub const CLIP_THRESHOLD: f32 = 0.999;
/// 重复削波统计窗口（毫秒）。
pub const CLIP_WINDOW_MS: u64 = 1_000;
/// 窗口内同名满幅度播放达到该次数时报告异常。
pub const REPEAT_CLIP_THRESHOLD: u32 = 3;

/// 不出声的后端。
pub struct Silent;

impl Backend for Silent {
    fn play(&mut self, _: &Play) {}
}

enum RawBackend {
    Device(Box<mw_audio_out::FallbackSpeaker>),
    Custom(Box<dyn Backend>),
}

/// 桌面音频后端包装：保留设备查询、切换、限频重连与通知语义，并可选挂载旁路采集。
pub(super) struct AudioBackend {
    inner: RawBackend,
    tap: Option<TapHandle>,
}

impl AudioBackend {
    fn wrap(inner: RawBackend, env_muted: bool) -> Self {
        let tap = tap::global_if_active();
        if env_muted {
            if let Some(t) = &tap {
                t.set_muted_by_env(true);
            }
        }
        Self { inner, tap }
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

    pub(super) fn advance_ms(&self, dt_ms: u32, mixer: &Mixer) {
        if let Some(t) = &self.tap {
            t.advance_ms(dt_ms, mixer);
        }
    }
}

impl Backend for AudioBackend {
    fn play(&mut self, play: &Play) {
        if let Some(t) = &self.tap {
            t.record_play(play);
        }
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
}

/// 音频异常检测状态：持续静音、丢弃激增、缺键与重复削波。
#[derive(Default)]
pub(super) struct AnomalyState {
    items: VecDeque<(u64, Value)>,
    next_seq: u64,
    elapsed_ms: u64,
    last_audible_ms: Option<u64>,
    silence_reported_ms: Option<u64>,
    drop_times_ms: VecDeque<u64>,
    drop_reported_ms: Option<u64>,
    clip_history: VecDeque<(u64, String)>,
    missing_keys: BTreeSet<String>,
    pub(super) muted_by_env: bool,
    pub(super) mixer_muted: bool,
    totals: [u64; 4], // [played, dropped, missing_keys, clipped]
}

fn due(last: Option<u64>, now: u64, win: u64) -> bool {
    last.is_none_or(|t| now >= t.saturating_add(win))
}

#[allow(dead_code)]
impl AnomalyState {
    fn push(&mut self, tick: u64, code: &str, msg: String, detail: Value) {
        let (kind, sev) = match code {
            "sustained_silence" => (AnomalyKind::AudioMutedUnexpected, Severity::Minor),
            "drop_burst" => (AnomalyKind::AudioClipOrDrop, Severity::Major),
            _ => (AnomalyKind::AudioClipOrDrop, Severity::Minor),
        };
        let seq = self.next_seq;
        self.next_seq += 1;
        if self.items.len() >= DEFAULT_ANOMALY_CAPACITY {
            self.items.pop_front();
        }
        let v = json!({"seq": seq, "sim_tick": tick, "kind": kind, "code": code, "severity": sev, "summary": msg, "detail": detail});
        self.items.push_back((seq, v));
    }

    pub(super) fn on_play(&mut self, tick: u64, play: &Play, gain: f32, muted: bool) {
        self.totals[0] += 1;
        if !muted {
            self.last_audible_ms = Some(self.elapsed_ms);
            self.silence_reported_ms = None;
        }
        if play.file.is_none() {
            self.totals[2] += 1;
            if self.missing_keys.insert(play.key.clone()) {
                let d = json!({"cue_id": play.key, "id": play.id, "total_missing_keys": self.totals[2]});
                self.push(tick, "missing_key", format!("音效缺键：{}", play.key), d);
            }
        }
        if !muted && gain >= CLIP_THRESHOLD {
            self.totals[3] += 1;
            let cut = self.elapsed_ms.saturating_sub(CLIP_WINDOW_MS);
            while self.clip_history.front().is_some_and(|(t, _)| *t < cut) {
                self.clip_history.pop_front();
            }
            self.clip_history
                .push_back((self.elapsed_ms, play.key.clone()));
            let n = self
                .clip_history
                .iter()
                .filter(|(_, k)| k == &play.key)
                .count() as u32;
            if n == REPEAT_CLIP_THRESHOLD {
                let d = json!({"cue_id": play.key, "count": n, "window_ms": CLIP_WINDOW_MS, "gain": gain});
                self.push(
                    tick,
                    "repeat_clip",
                    format!("音效重复削波：{}（{n} 次）", play.key),
                    d,
                );
            }
        }
    }

    pub(super) fn on_dropped(&mut self, tick: u64, key: &str) {
        self.totals[1] += 1;
        let cut = self.elapsed_ms.saturating_sub(DROP_WINDOW_MS);
        while self.drop_times_ms.front().is_some_and(|&t| t < cut) {
            self.drop_times_ms.pop_front();
        }
        self.drop_times_ms.push_back(self.elapsed_ms);
        let n = self.drop_times_ms.len() as u32;
        if n >= DROP_BURST_THRESHOLD && due(self.drop_reported_ms, self.elapsed_ms, DROP_WINDOW_MS)
        {
            self.drop_reported_ms = Some(self.elapsed_ms);
            let d = json!({"dropped_in_window": n, "window_ms": DROP_WINDOW_MS, "total_dropped": self.totals[1], "last_cue_id": key});
            self.push(
                tick,
                "drop_burst",
                format!("音效丢弃激增：{DROP_WINDOW_MS}ms 内丢弃 {n} 条"),
                d,
            );
        }
    }

    pub(super) fn advance_ms(&mut self, tick: u64, dt_ms: u32, mixer_muted: bool) {
        self.elapsed_ms = self.elapsed_ms.saturating_add(u64::from(dt_ms));
        self.mixer_muted = mixer_muted;
        let silent = self
            .elapsed_ms
            .saturating_sub(self.last_audible_ms.unwrap_or(0));
        if silent >= SUSTAINED_SILENCE_MS
            && due(
                self.silence_reported_ms,
                self.elapsed_ms,
                SUSTAINED_SILENCE_MS,
            )
        {
            self.silence_reported_ms = Some(self.elapsed_ms);
            let d = json!({"silent_ms": silent, "threshold_ms": SUSTAINED_SILENCE_MS, "muted_by_env": self.muted_by_env, "muted_by_mixer": self.mixer_muted});
            self.push(
                tick,
                "sustained_silence",
                format!("音频持续静音 {silent}ms"),
                d,
            );
        }
    }

    pub(super) fn summary_json(&self) -> Value {
        json!({"total_played": self.totals[0], "total_dropped": self.totals[1], "total_missing_keys": self.totals[2], "total_clipped": self.totals[3], "muted_by_env": self.muted_by_env, "mixer_muted": self.mixer_muted, "silent_ms": self.elapsed_ms.saturating_sub(self.last_audible_ms.unwrap_or(0))})
    }

    pub(super) fn since(&self, since: u64, limit: usize) -> (u64, Value, Vec<Value>) {
        let items = self
            .items
            .iter()
            .filter(|(s, _)| *s >= since)
            .take(limit)
            .map(|(_, v)| v.clone())
            .collect();
        (self.next_seq, self.summary_json(), items)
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
