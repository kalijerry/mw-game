//! 动态背景配乐调度器：按主菜单、昼夜、特色生态、水下、炽隙、终境与首领战状态平滑切换。
//!
//! 纯规则状态机，不读取墙钟或创建线程；仅使用调用方推进的 `dt_ms`。

mod mood;
pub use mood::MusicMood;

/// 调度器向音频层输出的配乐控制事件。
#[derive(Clone, Debug, PartialEq)]
pub enum MusicEvent {
    /// 开始播放一条原创配乐乐句（`gain` 范围 `0.0..=1.0`）。
    Play {
        mood: MusicMood,
        id: String,
        gain: f32,
        pitch: f32,
    },
    /// 当前调度器状态已切入静音间隔。
    EnterSilence,
}

/// 默认配乐静音间隔（毫秒）。
pub const DEFAULT_MUSIC_GAP_MS: u32 = 20_000;
/// 默认状态切换淡出/淡入时长（毫秒）。
pub const DEFAULT_MUSIC_FADE_MS: u32 = 2_500;
/// 静音间隔上限（毫秒）。
pub const MAX_MUSIC_GAP_MS: u32 = 300_000;
const MIN_FADE_MS: u32 = 250;
const MAX_FADE_MS: u32 = 15_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Silence {
        elapsed_ms: u32,
    },
    Playing {
        mood: MusicMood,
        elapsed_ms: u32,
        phrase_ms: u32,
    },
    FadingOut {
        from: MusicMood,
        elapsed_ms: u32,
        fade_ms: u32,
        start_gain_pm: u16,
    },
}

/// 确定性背景配乐状态机：支持平滑淡入淡出权重与可配置静音间隔。
#[derive(Clone, Debug)]
pub struct MusicScheduler {
    phase: Phase,
    gap_ms: u32,
    fade_ms: u32,
    gain: f32,
    cycle: u32,
}

impl Default for MusicScheduler {
    fn default() -> Self {
        Self::new(DEFAULT_MUSIC_GAP_MS, DEFAULT_MUSIC_FADE_MS)
    }
}

impl MusicScheduler {
    /// 创建调度器；首帧直接进入当前场景配乐，无需干等静音间隔。
    pub fn new(gap_ms: u32, fade_ms: u32) -> Self {
        let gap_ms = gap_ms.min(MAX_MUSIC_GAP_MS);
        let fade_ms = fade_ms.clamp(MIN_FADE_MS, MAX_FADE_MS);
        Self {
            phase: Phase::Silence { elapsed_ms: gap_ms },
            gap_ms,
            fade_ms,
            gain: 0.0,
            cycle: 0,
        }
    }

    /// 更新曲间静音间隔（毫秒），上限 300 秒。
    pub fn set_gap_ms(&mut self, gap_ms: u32) {
        self.gap_ms = gap_ms.min(MAX_MUSIC_GAP_MS);
    }

    /// 读取当前静音间隔（毫秒）。
    pub fn gap_ms(&self) -> u32 {
        self.gap_ms
    }

    /// 读取当前瞬时包络增益（`0.0..=1.0`，淡入淡出时平滑过渡）。
    pub fn current_gain(&self) -> f32 {
        self.gain
    }

    /// 返回当前正在播放或淡出的配乐情绪。
    pub fn active_mood(&self) -> Option<MusicMood> {
        match self.phase {
            Phase::Silence { .. } => None,
            Phase::Playing { mood, .. } => Some(mood),
            Phase::FadingOut { from, .. } => Some(from),
        }
    }

    /// 推进调度器 `dt_ms` 毫秒，返回本帧需要触发的配乐事件。
    pub fn tick(&mut self, dt_ms: u32, target: MusicMood) -> Option<MusicEvent> {
        match self.phase {
            Phase::Silence { elapsed_ms } => {
                let next = elapsed_ms.saturating_add(dt_ms);
                self.gain = 0.0;
                if next >= self.gap_ms {
                    return Some(self.start_mood(target));
                }
                self.phase = Phase::Silence { elapsed_ms: next };
                None
            }
            Phase::Playing {
                mood,
                elapsed_ms,
                phrase_ms,
            } => {
                if mood != target {
                    let start_gain_pm = (self.gain.clamp(0.0, 1.0) * 1_000.0).round() as u16;
                    self.phase = Phase::FadingOut {
                        from: mood,
                        elapsed_ms: 0,
                        fade_ms: self.fade_ms,
                        start_gain_pm,
                    };
                    if start_gain_pm == 0 {
                        return Some(self.start_mood(target));
                    }
                    return self.tick(0, target);
                }
                let next = elapsed_ms.saturating_add(dt_ms);
                self.gain = envelope_gain(next, phrase_ms, self.fade_ms);
                if next >= phrase_ms {
                    if self.gap_ms == 0 {
                        return Some(self.start_mood(target));
                    }
                    self.phase = Phase::Silence { elapsed_ms: 0 };
                    self.gain = 0.0;
                    return Some(MusicEvent::EnterSilence);
                }
                self.phase = Phase::Playing {
                    mood,
                    elapsed_ms: next,
                    phrase_ms,
                };
                None
            }
            Phase::FadingOut {
                from,
                elapsed_ms,
                fade_ms,
                start_gain_pm,
            } => {
                if target == from {
                    self.phase = Phase::Playing {
                        mood: from,
                        elapsed_ms: fade_ms.min(from.phrase_ms() / 2),
                        phrase_ms: from.phrase_ms(),
                    };
                    self.gain = (f32::from(start_gain_pm) / 1_000.0).clamp(0.0, 1.0);
                    return None;
                }
                let next = elapsed_ms.saturating_add(dt_ms);
                let dur = fade_ms.max(1);
                let base = f32::from(start_gain_pm) / 1_000.0;
                self.gain = (base * (1.0 - next as f32 / dur as f32)).clamp(0.0, 1.0);
                if next >= dur {
                    return Some(self.start_mood(target));
                }
                self.phase = Phase::FadingOut {
                    from,
                    elapsed_ms: next,
                    fade_ms: dur,
                    start_gain_pm,
                };
                None
            }
        }
    }

    fn start_mood(&mut self, mood: MusicMood) -> MusicEvent {
        let phrase_ms = mood.phrase_ms();
        let pitch = match self.cycle % 3 {
            0 => 1.0,
            1 => 0.943_874,
            _ => 1.059_463,
        };
        self.cycle = self.cycle.wrapping_add(1);
        self.phase = Phase::Playing {
            mood,
            elapsed_ms: 0,
            phrase_ms,
        };
        self.gain = 0.0;
        let base_gain = match mood {
            MusicMood::Boss => 0.85,
            MusicMood::MainMenu => 0.65,
            MusicMood::Underwater => 0.55,
            _ => 0.6,
        };
        MusicEvent::Play {
            mood,
            id: mood.id(),
            gain: base_gain,
            pitch,
        }
    }
}

fn envelope_gain(elapsed_ms: u32, phrase_ms: u32, fade_ms: u32) -> f32 {
    let total = phrase_ms.max(1) as f32;
    let fade = (fade_ms as f32).min(total * 0.45).max(1.0);
    let t = elapsed_ms as f32;
    let fade_in = (t / fade).clamp(0.0, 1.0);
    let fade_out = ((total - t) / fade).clamp(0.0, 1.0);
    fade_in.min(fade_out)
}
