//! 音频分类音量、失焦静音与单独静音集合设置。
//!
//! 本模块不依赖音频后端或具体玩法包：玩法包与资源包使用 `namespace:path`
//! 字符串键登记音效元数据，设置层负责旧配置兼容、越界收敛与有效增益计算。

pub use super::audio_registry::{SoundDef, SoundRegistry};
pub use super::audio_spatial::SpatialAudioMode;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// 默认配乐静音间隔（秒）。
pub const DEFAULT_MUSIC_GAP_SECS: u32 = 20;
/// 可配置的配乐静音间隔上限（秒）。
pub const MAX_MUSIC_GAP_SECS: u32 = 180;

fn default_music_gap_secs() -> u32 {
    DEFAULT_MUSIC_GAP_SECS
}

/// 把浮点音量收敛到 `0.0..=1.0`。`NaN` 视为 `0.0`，避免异常值进入混音输出。
fn clamp_unit(v: f32) -> f32 {
    if v.is_nan() {
        0.0
    } else {
        v.clamp(0.0, 1.0)
    }
}

/// 混音通道分类，每类拥有独立音量。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SoundChannel {
    /// 背景音乐。
    Music,
    /// 环境声（风、雨、洞穴等）。
    Ambient,
    /// 方块挖掘、放置与破坏音效。
    Blocks,
    /// 脚步、落地、入水等移动音效。
    Movement,
    /// 生物与角色发声。
    Creatures,
    /// 界面点击与提示音。
    Ui,
}

impl SoundChannel {
    /// 全部混音通道，按设置页推荐顺序排列。
    pub const ALL: [SoundChannel; 6] = [
        Self::Music,
        Self::Ambient,
        Self::Blocks,
        Self::Movement,
        Self::Creatures,
        Self::Ui,
    ];

    /// 面向玩家的本地化通道名称。
    pub fn label(self) -> String {
        let key = match self {
            Self::Music => "settings.audio.music",
            Self::Ambient => "settings.audio.ambient",
            Self::Blocks => "settings.audio.blocks",
            Self::Movement => "settings.audio.movement",
            Self::Creatures => "settings.audio.creatures",
            Self::Ui => "settings.audio.ui",
        };
        crate::i18n::tr(key)
    }

    /// 序列化与配置使用的稳定键名。
    pub fn key(self) -> &'static str {
        match self {
            Self::Music => "music",
            Self::Ambient => "ambient",
            Self::Blocks => "blocks",
            Self::Movement => "movement",
            Self::Creatures => "creatures",
            Self::Ui => "ui",
        }
    }
}

/// 各混音通道音量、失焦静音选项与单独静音的声音 ID 集合。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AudioSettings {
    /// 音乐音量，`0.0..=1.0`。
    pub music: f32,
    /// 环境音音量，`0.0..=1.0`。
    pub ambient: f32,
    /// 方块音效音量，`0.0..=1.0`。
    pub blocks: f32,
    /// 移动音效音量，`0.0..=1.0`。
    pub movement: f32,
    /// 生物音效音量，`0.0..=1.0`。
    pub creatures: f32,
    /// 界面音效音量，`0.0..=1.0`。
    pub ui: f32,
    /// 窗口失去焦点时是否静音。
    pub mute_unfocused: bool,
    /// 空间音频渲染模式。
    #[serde(default)]
    pub spatial_mode: SpatialAudioMode,
    /// 单独静音的声音 ID 集合（如 `base:step.stone`），默认为空。
    #[serde(default)]
    pub muted_sounds: BTreeSet<String>,
    /// 背景配乐曲间静音间隔（秒），范围 `0..=180`。
    #[serde(default = "default_music_gap_secs")]
    pub music_gap_secs: u32,
    /// 无障碍实时音效字幕开关。
    #[serde(default)]
    pub subtitles: bool,
}

impl Default for AudioSettings {
    fn default() -> Self {
        Self {
            music: 1.0,
            ambient: 1.0,
            blocks: 1.0,
            movement: 1.0,
            creatures: 1.0,
            ui: 1.0,
            mute_unfocused: false,
            spatial_mode: SpatialAudioMode::Auto,
            muted_sounds: BTreeSet::new(),
            music_gap_secs: DEFAULT_MUSIC_GAP_SECS,
            subtitles: false,
        }
    }
}

impl AudioSettings {
    /// 将所有通道音量收敛到 `0.0..=1.0`；`NaN` 会被重置为 `0.0`，静音 ID 去空白并丢弃空串。
    pub fn clamped(self) -> Self {
        let muted_sounds = self
            .muted_sounds
            .into_iter()
            .map(|id| id.trim().to_owned())
            .filter(|id| !id.is_empty())
            .collect();
        Self {
            music: clamp_unit(self.music),
            ambient: clamp_unit(self.ambient),
            blocks: clamp_unit(self.blocks),
            movement: clamp_unit(self.movement),
            creatures: clamp_unit(self.creatures),
            ui: clamp_unit(self.ui),
            mute_unfocused: self.mute_unfocused,
            spatial_mode: self.spatial_mode,
            muted_sounds,
            music_gap_secs: self.music_gap_secs.min(MAX_MUSIC_GAP_SECS),
            subtitles: self.subtitles,
        }
    }

    /// 读取指定通道的当前音量。
    pub fn channel_volume(&self, ch: SoundChannel) -> f32 {
        match ch {
            SoundChannel::Music => self.music,
            SoundChannel::Ambient => self.ambient,
            SoundChannel::Blocks => self.blocks,
            SoundChannel::Movement => self.movement,
            SoundChannel::Creatures => self.creatures,
            SoundChannel::Ui => self.ui,
        }
    }

    /// 设置指定通道音量并收敛到 `0.0..=1.0`。
    pub fn set_channel_volume(&mut self, ch: SoundChannel, v: f32) {
        let v = clamp_unit(v);
        match ch {
            SoundChannel::Music => self.music = v,
            SoundChannel::Ambient => self.ambient = v,
            SoundChannel::Blocks => self.blocks = v,
            SoundChannel::Movement => self.movement = v,
            SoundChannel::Creatures => self.creatures = v,
            SoundChannel::Ui => self.ui = v,
        }
    }

    /// 判断某个声音 ID 是否被单独静音。
    pub fn is_sound_muted(&self, id: &str) -> bool {
        self.muted_sounds.contains(id)
    }

    /// 设置某个声音 ID 的单独静音状态。
    pub fn set_sound_muted(&mut self, id: &str, muted: bool) {
        let trimmed = id.trim();
        if trimmed.is_empty() {
            return;
        }
        if muted {
            self.muted_sounds.insert(trimmed.to_owned());
        } else {
            self.muted_sounds.remove(trimmed);
        }
    }

    /// 清空全部单独静音记录。
    pub fn clear_muted_sounds(&mut self) {
        self.muted_sounds.clear();
    }

    /// 计算总音量、通道音量与失焦状态叠加后的最终增益（`0.0..=1.0`）。
    pub fn effective_gain(&self, master: f32, ch: SoundChannel, focused: bool) -> f32 {
        if !focused && self.mute_unfocused {
            return 0.0;
        }
        clamp_unit(master) * clamp_unit(self.channel_volume(ch))
    }
}
