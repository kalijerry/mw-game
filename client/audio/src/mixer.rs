//! 混音规则：六通道音量、失焦静音、距离衰减、冷却与发声数上限。只做决定，不出声。

use crate::registry::{attenuation, clamp_unit};
use crate::space::{place_spatial, Surroundings};
use crate::spatial::{ListenerPose, SpatialState};
use crate::vary::{cooldown_ms, default_distance, family, hash, jitter, voice_ms, MAX_PER_FAMILY};
use crate::{Backend, Category, Channel, Cue, Play, Sound, SoundRegistry, SoundTable};
use std::collections::{BTreeSet, HashMap, VecDeque};
mod mute;
mod submit_inner;

pub use mute::{PreviewBlocked, MAX_RECENT_SOUNDS};

/// 同名音效的默认最短间隔毫秒：挖掘的重复声不会糊成一片。
pub(crate) const DEFAULT_COOLDOWN_MS: u32 = 80;
/// 同一时刻最多多少个声音在响（各类计时见 [`voice_ms`]）。
const MAX_VOICES: usize = 16;

/// 纯规则混音器：维护总音量、六通道音量、聚焦状态、听者位置、冷却与声音登记表。
pub struct Mixer {
    /// 总音量（`0.0..=1.0`）。
    pub master: f32,
    channels: [f32; 6],
    mute_unfocused: bool,
    focused: bool,
    pub(crate) spatial: SpatialState,
    now_ms: u64,
    last: HashMap<String, u64>,
    last_file: HashMap<String, String>,
    /// 正在响的声音：结束时刻与类别。
    voices: Vec<(u64, String)>,
    table: SoundTable,
    registry: SoundRegistry,
    counter: usize,
    muted: BTreeSet<String>,
    recent: VecDeque<(String, Channel)>,
    recent_rev: u64,
}

impl Mixer {
    /// 使用给定的资源包音效表创建混音器。
    pub fn new(table: SoundTable) -> Self {
        Self {
            master: 1.0,
            channels: [1.0; 6],
            mute_unfocused: false,
            focused: true,
            spatial: SpatialState::default(),
            now_ms: 0,
            last: HashMap::new(),
            last_file: HashMap::new(),
            voices: Vec::new(),
            table,
            registry: SoundRegistry::new(),
            counter: 0,
            muted: BTreeSet::new(),
            recent: VecDeque::new(),
            recent_rev: 0,
        }
    }

    /// 设置总音量并收敛到 `0.0..=1.0`（`NaN` 视为 `0.0`）。
    pub fn set_master(&mut self, v: f32) {
        self.master = clamp_unit(v);
    }

    /// 设置指定通道音量并收敛到 `0.0..=1.0`（`NaN` 视为 `0.0`）。
    pub fn set_channel(&mut self, channel: Channel, v: f32) {
        self.channels[channel.index()] = clamp_unit(v);
    }

    /// 读取指定通道音量。
    pub fn channel_volume(&self, channel: Channel) -> f32 {
        self.channels[channel.index()]
    }

    /// 设置旧分类音量，内部映射到六通道 [`Channel`]。
    pub fn set_category(&mut self, c: Category, v: f32) {
        self.set_channel(c.channel(), v);
    }

    /// 设置窗口失焦时是否静音。
    pub fn set_mute_unfocused(&mut self, mute: bool) {
        self.mute_unfocused = mute;
    }

    /// 读取窗口失焦静音开关。
    pub fn mute_unfocused(&self) -> bool {
        self.mute_unfocused
    }

    /// 设置窗口当前是否聚焦。
    pub fn set_focused(&mut self, focused: bool) {
        self.focused = focused;
    }

    /// 读取窗口聚焦状态。
    pub fn focused(&self) -> bool {
        self.focused
    }

    /// 设置听者世界坐标（`None` 表示不做距离衰减）。
    pub fn set_listener(&mut self, pos: Option<[f64; 3]>) {
        self.spatial.listener = pos;
    }

    /// 设置听者右手方向的水平单位向量 `(x, z)`，决定左右声像。
    pub fn set_right(&mut self, right: [f32; 2]) {
        self.spatial.pose = ListenerPose::from_right_xz(right);
    }

    /// 设置听者所在环境（水下、室内）。
    pub fn set_surroundings(&mut self, surroundings: Surroundings) {
        self.spatial.surroundings = surroundings;
    }

    /// 读取当前听者世界坐标。
    pub fn listener(&self) -> Option<[f64; 3]> {
        self.spatial.listener
    }

    /// 计算总音量、通道音量与失焦状态叠加后的最终增益（`0.0..=1.0`，`NaN` 安全）。
    pub fn effective_gain(&self, channel: Channel) -> f32 {
        if !self.focused && self.mute_unfocused {
            return 0.0;
        }
        clamp_unit(self.master) * clamp_unit(self.channel_volume(channel))
    }

    /// 计算 3D 空间音乐（如唱片机）的实时增益、左右声像与可选水下低通截止频率。
    pub fn spatial_music(&self, at: [f64; 3], max_distance: f32) -> (f32, f32, Option<f32>) {
        let dist = attenuation(Some(at), self.spatial.listener, Some(max_distance));
        let (space, space_gain) = place_spatial(&self.spatial, Channel::Music, Some(at));
        let gain = (self.effective_gain(Channel::Music) * dist * space_gain).min(1.0);
        (gain, space.pan, space.cutoff_hz)
    }

    /// 替换资源包音效对应表。
    pub fn set_table(&mut self, table: SoundTable) {
        self.table = table;
    }

    /// 替换声音登记表。
    pub fn set_registry(&mut self, registry: SoundRegistry) {
        self.registry = registry;
    }

    /// 读取声音登记表。
    pub fn registry(&self) -> &SoundRegistry {
        &self.registry
    }

    /// 可变访问声音登记表。
    pub fn registry_mut(&mut self) -> &mut SoundRegistry {
        &mut self.registry
    }

    /// 资源包对应表（或登记表回退链）里有没有这个音效名/ID。
    pub fn has_sound(&self, key: &str) -> bool {
        if self.table.files(key).is_some() {
            return true;
        }
        self.registry.resolve_file(key, &self.table, 0).is_some()
    }

    /// 时间向前走。
    pub fn tick(&mut self, dt_ms: u32) {
        self.now_ms += u64::from(dt_ms);
        let now = self.now_ms;
        self.voices.retain(|(end, _)| *end > now);
    }

    /// 提交内置枚举提示。音量为 0、冷却内、发声数满了或超出听距都不播。
    pub fn submit(&mut self, cue: Cue) -> Option<Play> {
        let id = cue.sound.id();
        let key = cue.sound.key();
        let channel = cue.sound.channel();
        self.submit_inner(
            Some(cue.sound),
            id,
            key,
            channel,
            cue.at,
            cue.volume,
            cue.pitch,
        )
    }

    /// 提交任意命名空间音效（如玩法包登记的音效），与内置 [`Cue`] 共用同一混音路径。
    pub fn submit_id(
        &mut self,
        id: &str,
        channel: Channel,
        at: Option<[f64; 3]>,
        volume: f32,
        pitch: f32,
    ) -> Option<Play> {
        let key = id.strip_prefix("base:").unwrap_or(id).to_string();
        self.submit_inner(None, id.to_string(), key, channel, at, volume, pitch)
    }

    /// 按登记表元数据提交音效；未登记则返回 `None`。
    pub fn submit_def(
        &mut self,
        id: &str,
        at: Option<[f64; 3]>,
        volume: f32,
        pitch: f32,
    ) -> Option<Play> {
        let channel = self.registry.get(id)?.channel;
        self.submit_id(id, channel, at, volume, pitch)
    }
}
