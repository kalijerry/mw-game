//! 被动音频事件旁路采集：实现 [`mw_audio::Backend`] 的环形缓冲包装。
//!
//! 仅在代理启用或测试显式注入 [`TapHandle`] 时分配缓冲并记录；未启用代理时零分配直通。

pub use super::backend::DEFAULT_ANOMALY_CAPACITY;
use super::backend::{self, AnomalyState};
pub use super::backend::{azimuth_deg_from_space, distance_band_from_space, map_channel};
#[cfg(test)]
pub use super::backend::{DROP_BURST_THRESHOLD, REPEAT_CLIP_THRESHOLD, SUSTAINED_SILENCE_MS};
use mw_audio::{Backend, Channel, Cue, Mixer, Play};
use mw_playtest::AudioCue;
use serde_json::Value;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, OnceLock};

/// 默认音效线索环形缓冲容量。
pub const DEFAULT_CAPACITY: usize = 256;

/// 有界被动音频事件环形缓冲与异常检测器。
pub struct TapBuffer {
    cap: usize,
    cues: VecDeque<AudioCue>,
    next_cue_seq: u64,
    sim_tick: u64,
    external_clock: bool,
    anomalies: AnomalyState,
}

#[allow(dead_code)]
impl TapBuffer {
    /// 创建指定容量的环形缓冲。
    pub fn new(cap: usize) -> Self {
        Self {
            cap: cap.max(1),
            cues: VecDeque::new(),
            next_cue_seq: 0,
            sim_tick: 0,
            external_clock: false,
            anomalies: AnomalyState::default(),
        }
    }

    fn push_cue(&mut self, mut cue: AudioCue) {
        cue.seq = self.next_cue_seq;
        cue.sim_tick = self.sim_tick;
        self.next_cue_seq += 1;
        if self.cues.len() >= self.cap {
            self.cues.pop_front();
        }
        self.cues.push_back(cue);
    }

    /// 记录一条已通过混音器进入后端的播放指令。
    pub fn record_play(&mut self, play: &Play) {
        let gain = if play.volume.is_nan() {
            0.0
        } else {
            play.volume.clamp(0.0, 1.0)
        };
        let muted = self.anomalies.muted_by_env || self.anomalies.mixer_muted || gain <= 0.001;
        self.anomalies.on_play(self.sim_tick, play, gain, muted);
        self.push_cue(AudioCue {
            seq: 0,
            sim_tick: self.sim_tick,
            cue_id: play.key.clone(),
            channel: map_channel(play.channel),
            azimuth_deg: azimuth_deg_from_space(&play.space),
            distance_band: distance_band_from_space(&play.space),
            gain,
            muted,
            occluded: play.space.room || play.space.cutoff_hz.is_some(),
            dropped: false,
        });
    }

    /// 记录一条被混音器丢弃的提示（不保存世界坐标）。
    pub fn record_dropped(&mut self, cue: Cue, listener: Option<[f64; 3]>, muted: bool) {
        let key = cue.sound.key();
        self.anomalies.on_dropped(self.sim_tick, &key);
        self.push_cue(AudioCue {
            seq: 0,
            sim_tick: self.sim_tick,
            cue_id: key,
            channel: map_channel(cue.sound.channel()),
            azimuth_deg: 0.0,
            distance_band: backend::distance_band_between(cue.at, listener),
            gain: 0.0,
            muted: muted || self.anomalies.muted_by_env,
            occluded: false,
            dropped: true,
        });
    }

    /// 与外部权威模拟拍号同步（同步后 `advance_ms` 不再自增帧计数）。
    pub fn sync_sim_tick(&mut self, sim_tick: u64) {
        self.sim_tick = sim_tick;
        self.external_clock = true;
    }

    /// 推进采样时间并检测持续静音异常。
    pub fn advance_ms(&mut self, dt_ms: u32, mixer_muted: bool) {
        if !self.external_clock {
            self.sim_tick += 1;
        }
        self.anomalies.advance_ms(self.sim_tick, dt_ms, mixer_muted);
    }

    /// 返回统计摘要 JSON。
    pub fn summary_json(&self) -> Value {
        self.anomalies.summary_json()
    }

    /// 查询 `seq >= since` 的音效线索与下一序号。
    pub fn cues_since(&self, since: u64, limit: usize) -> (u64, Vec<AudioCue>) {
        let items = self
            .cues
            .iter()
            .filter(|c| c.seq >= since)
            .take(limit)
            .cloned()
            .collect();
        (self.next_cue_seq, items)
    }

    /// 查询 `seq >= since` 的异常记录、下一序号与统计摘要 JSON。
    pub fn anomalies_since(&self, since: u64, limit: usize) -> (u64, Value, Vec<Value>) {
        self.anomalies.since(since, limit)
    }
}

/// 可跨线程共享的旁路采集句柄。
#[derive(Clone)]
pub struct TapHandle(Arc<Mutex<TapBuffer>>);

#[allow(dead_code)]
impl TapHandle {
    /// 创建独立句柄（测试与局部采样使用）。
    pub fn new(cap: usize) -> Self {
        Self(Arc::new(Mutex::new(TapBuffer::new(cap))))
    }

    /// 标记是否由环境变量 `MW_MUTE` 显式静音。
    pub fn set_muted_by_env(&self, muted: bool) {
        if let Ok(mut b) = self.0.lock() {
            b.anomalies.muted_by_env = muted;
        }
    }

    /// 记录一条播放指令。
    pub fn record_play(&self, play: &Play) {
        if let Ok(mut b) = self.0.lock() {
            b.record_play(play);
        }
    }

    /// 记录一条被混音丢弃的提示。
    pub fn record_dropped(&self, mixer: &Mixer, cue: Cue) {
        let muted = mixer.effective_gain(cue.sound.channel()) <= 0.001;
        if let Ok(mut b) = self.0.lock() {
            b.record_dropped(cue, mixer.listener(), muted);
        }
    }

    /// 与外部权威模拟拍号同步。
    pub fn sync_sim_tick(&self, sim_tick: u64) {
        if let Ok(mut b) = self.0.lock() {
            b.sync_sim_tick(sim_tick);
        }
    }

    /// 推进采样时间并同步混音器静音状态。
    pub fn advance_ms(&self, dt_ms: u32, mixer: &Mixer) {
        let muted = Channel::ALL
            .iter()
            .all(|&c| mixer.effective_gain(c) <= 0.001);
        if let Ok(mut b) = self.0.lock() {
            b.advance_ms(dt_ms, muted);
        }
    }

    /// 查询 `seq >= since` 的音效线索。
    pub fn cues_since(&self, since: u64, limit: usize) -> (u64, Vec<AudioCue>) {
        self.0
            .lock()
            .map(|b| b.cues_since(since, limit))
            .unwrap_or((0, Vec::new()))
    }

    /// 查询 `seq >= since` 的异常记录与摘要 JSON。
    pub fn anomalies_since(&self, since: u64, limit: usize) -> (u64, Value, Vec<Value>) {
        self.0
            .lock()
            .map(|b| b.anomalies_since(since, limit))
            .unwrap_or_else(|_| (0, AnomalyState::default().summary_json(), Vec::new()))
    }
}

static GLOBAL_TAP: OnceLock<TapHandle> = OnceLock::new();

/// 仅在代理启用时返回进程级旁路采集句柄；未启用时直接返回 `None`，不触发分配。
pub fn global_if_active() -> Option<TapHandle> {
    if !crate::agent::active() {
        return None;
    }
    Some(
        GLOBAL_TAP
            .get_or_init(|| TapHandle::new(DEFAULT_CAPACITY))
            .clone(),
    )
}

/// 包装任意 [`Backend`] 的被动旁路采集器；未绑定句柄时零分配直通。
#[allow(dead_code)]
pub struct TapBackend<B> {
    inner: B,
    tap: Option<TapHandle>,
}

#[allow(dead_code)]
impl<B> TapBackend<B> {
    /// 构造直通包装器（不分配、不加锁）。
    pub fn passthrough(inner: B) -> Self {
        Self { inner, tap: None }
    }

    /// 构造绑定指定采集句柄的包装器。
    pub fn new(inner: B, tap: TapHandle) -> Self {
        Self {
            inner,
            tap: Some(tap),
        }
    }
}

impl<B: Backend> Backend for TapBackend<B> {
    fn play(&mut self, play: &Play) {
        if let Some(tap) = &self.tap {
            tap.record_play(play);
        }
        self.inner.play(play);
    }

    fn take_notice(&mut self) -> Option<String> {
        self.inner.take_notice()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_audio::{Sound, Space};
    use mw_playtest::AudioDistanceBand;

    #[derive(Default)]
    struct Count(usize);
    impl Backend for Count {
        fn play(&mut self, _: &Play) {
            self.0 += 1;
        }
    }

    #[test]
    fn ring_buffer_evicts_oldest_and_passthrough_is_transparent() {
        let mut raw = TapBackend::passthrough(Count::default());
        let p = Play {
            sound: Some(Sound::Bell),
            id: "base:bell".into(),
            key: "bell".into(),
            channel: Channel::Blocks,
            file: Some("bell.wav".into()),
            at: Some([10.0, 20.0, 30.0]),
            volume: 0.5,
            pitch: 1.0,
            space: Space {
                positioned: true,
                dir: [-1.0, 0.0, 0.0],
                distance: 5.0,
                ..Space::default()
            },
        };
        raw.play(&p);
        assert_eq!(raw.inner.0, 1);

        let tap = TapHandle::new(2);
        let mut wrapped = TapBackend::new(Count::default(), tap.clone());
        wrapped.play(&p);
        wrapped.play(&p);
        wrapped.play(&p);
        assert_eq!(wrapped.inner.0, 3);
        let (next, cues) = tap.cues_since(0, 10);
        assert_eq!(next, 3);
        assert_eq!(cues.len(), 2);
        assert_eq!(cues[0].seq, 1);
        assert!((cues[0].azimuth_deg + 90.0).abs() < 1e-3);
        assert_eq!(cues[0].distance_band, AudioDistanceBand::Near);
    }
}
