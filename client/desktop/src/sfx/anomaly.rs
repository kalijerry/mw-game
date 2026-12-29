//! 音频异常检测状态与上下文策略：区分标题、加载、静立待机与活跃期待播上下文。

use mw_audio::Play;
use mw_playtest::{AnomalyKind, Severity};
use serde_json::{json, Value};
use std::collections::{BTreeSet, VecDeque};

/// 默认异常环形缓冲容量。
pub const DEFAULT_ANOMALY_CAPACITY: usize = 128;
/// 活跃期待播上下文下的持续静音告警阈值（毫秒）。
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

/// 音频上下文：区分非游玩界面、无持续发声源的正常待机与期望持续出声的活跃游玩。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AudioContext {
    /// 标题页：无持续背景音，正常静音不告警。
    Title,
    /// 加载页：无持续背景音，正常静音不告警。
    Loading,
    /// 游玩中但无持续预期声源（无背景音乐、无雨/蜂鸣器/汽轮机、静立待机）。
    #[default]
    Idle,
    /// 活跃游玩且存在明确持续发声预期（如降雨、附近鸣响蜂鸣器/运行中汽轮机等）。
    ActiveExpected,
}

impl AudioContext {
    /// 当前上下文是否期望持续产出可听音频。
    pub fn expects_audio(self) -> bool {
        matches!(self, Self::ActiveExpected)
    }

    /// 返回对外报告的稳定上下文标签。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Title => "title",
            Self::Loading => "loading",
            Self::Idle => "idle",
            Self::ActiveExpected => "active_expected",
        }
    }
}

/// 音频异常检测状态：持续静音、丢弃激增、缺键与重复削波。
#[derive(Default)]
pub(super) struct AnomalyState {
    items: VecDeque<(u64, Value)>,
    next_seq: u64,
    elapsed_ms: u64,
    expected_silent_ms: u64,
    last_audible_ms: Option<u64>,
    silence_reported_ms: Option<u64>,
    context: AudioContext,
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
        let v = json!({
            "seq": seq,
            "sim_tick": tick,
            "kind": kind,
            "code": code,
            "severity": sev,
            "summary": msg,
            "detail": detail,
        });
        self.items.push_back((seq, v));
    }

    pub(super) fn set_context(&mut self, context: AudioContext) {
        if self.context != context {
            self.context = context;
            if !context.expects_audio() {
                self.expected_silent_ms = 0;
                self.silence_reported_ms = None;
            }
        }
    }

    pub(super) fn on_play(&mut self, tick: u64, play: &Play, gain: f32, muted: bool) {
        self.totals[0] += 1;
        if !muted {
            self.last_audible_ms = Some(self.elapsed_ms);
            self.expected_silent_ms = 0;
            self.silence_reported_ms = None;
        }
        let procedural = play.key.starts_with("music.")
            || play.key.starts_with("ambient.")
            || play.key.starts_with("horn_call.");
        if play.file.is_none() && !procedural {
            self.totals[2] += 1;
            if self.missing_keys.insert(play.key.clone()) {
                let d = json!({
                    "cue_id": play.key,
                    "id": play.id,
                    "total_missing_keys": self.totals[2],
                });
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
                let d = json!({
                    "cue_id": play.key,
                    "count": n,
                    "window_ms": CLIP_WINDOW_MS,
                    "gain": gain,
                });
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
            let d = json!({
                "dropped_in_window": n,
                "window_ms": DROP_WINDOW_MS,
                "total_dropped": self.totals[1],
                "last_cue_id": key,
            });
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
        if !self.context.expects_audio() {
            return;
        }
        self.expected_silent_ms = self.expected_silent_ms.saturating_add(u64::from(dt_ms));
        if self.expected_silent_ms >= SUSTAINED_SILENCE_MS
            && due(
                self.silence_reported_ms,
                self.expected_silent_ms,
                SUSTAINED_SILENCE_MS,
            )
        {
            self.silence_reported_ms = Some(self.expected_silent_ms);
            let silent = self.total_silent_ms();
            let d = json!({
                "silent_ms": silent,
                "expected_silent_ms": self.expected_silent_ms,
                "threshold_ms": SUSTAINED_SILENCE_MS,
                "audio_context": self.context.as_str(),
                "muted_by_env": self.muted_by_env,
                "muted_by_mixer": self.mixer_muted,
            });
            self.push(
                tick,
                "sustained_silence",
                format!("音频持续静音 {}ms", self.expected_silent_ms),
                d,
            );
        }
    }

    fn total_silent_ms(&self) -> u64 {
        self.elapsed_ms
            .saturating_sub(self.last_audible_ms.unwrap_or(0))
    }

    pub(super) fn summary_json(&self) -> Value {
        json!({
            "total_played": self.totals[0],
            "total_dropped": self.totals[1],
            "total_missing_keys": self.totals[2],
            "total_clipped": self.totals[3],
            "muted_by_env": self.muted_by_env,
            "mixer_muted": self.mixer_muted,
            "silent_ms": self.total_silent_ms(),
            "expected_silent_ms": self.expected_silent_ms,
            "audio_context": self.context.as_str(),
        })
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

#[cfg(test)]
mod tests;
