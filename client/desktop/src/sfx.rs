//! 音效：把每帧的游戏状态变化翻译成 `mw-audio` 的提示。
//!
//! 只读游戏，不改游戏。真正出声的后端是 [`Backend`]：默认接入支持热回退与限频重连的
//! [`mw_audio_out::FallbackSpeaker`]，测试或 `MW_MUTE` 环境下使用丢弃一切的 [`Silent`]。

use glam::DVec3;
use mw_audio::{
    surface_of, Backend, Cue, Mixer, Sound, SoundTable, Stepper, Surface, Surroundings,
};
use mw_play::{FrameOutput, VoxelGame};
use mw_world::{BlockPos, BlockRegistry, Coord};

mod ambient;
mod anomaly;
mod backend;
mod blast;
mod horn;
mod horns;
mod jukebox;
mod machines;
mod materials;
mod mining;
mod music;
mod naval;
mod notes;
mod settings;
mod subtitles;
mod surroundings;
pub mod tap;
mod turbine;
mod ui;
mod weather;

use backend::AudioBackend;
pub use backend::Silent;
pub use ui::push_egui_sound;
mod update;

pub struct Sfx {
    pub mixer: Mixer,
    backend: AudioBackend,
    pending_notice: Option<String>,
    stepper: Stepper,
    last_pos: Option<DVec3>,
    was_ground: bool,
    was_liquid: bool,
    swim_dist: f32,
    fall_speed: f32,
    mining: mining::MiningSound,
    weather: weather::WeatherSound,
    horn: horn::HornSound,
    jukebox: jukebox::JukeboxSound,
    turbine: turbine::TurbineSound,
    machines: machines::MachineSounds,
    blast: blast::BlastSound,
    naval: naval::NavalSound,
    notes: notes::NoteSound,
    music: music::MusicHost,
    ambient: ambient::AmbientHost,
    subtitles: subtitles::SubtitleHost,
    last_vols: Option<[f32; 7]>,
    preview_cooldown_ms: u32,
    /// 已经响过的敲钟次数。
    rung: u32,
}

impl Default for Sfx {
    fn default() -> Self {
        Self::new(SoundTable::default(), Box::new(Silent))
    }
}

impl Sfx {
    /// 打开默认输出设备的音效：读资源包的 `sounds.txt`，接声卡。没有声卡或设了 `MW_MUTE` 就接不出声的后端。
    #[cfg(test)]
    pub fn open(pack: Option<std::path::PathBuf>) -> Self {
        Self::open_with_device(pack, None)
    }

    /// 打开指定输出设备的音效（`None` 为默认设备）。打开失败时回退到无声并保留提示供 HUD 显示。
    pub fn open_with_device(pack: Option<std::path::PathBuf>, device: Option<&str>) -> Self {
        let table = pack
            .as_ref()
            .and_then(|d| std::fs::read_to_string(d.join("sounds.txt")).ok())
            .map(|t| SoundTable::parse(&t))
            .unwrap_or_default();
        let (backend, pending_notice) = if std::env::var_os("MW_MUTE").is_some() {
            (AudioBackend::muted(Box::new(Silent)), None)
        } else {
            let mut speaker = mw_audio_out::FallbackSpeaker::open(device, pack);
            let notice = speaker.take_notice();
            if let Some(msg) = &notice {
                eprintln!("{msg}");
            }
            (AudioBackend::device(Box::new(speaker)), notice)
        };
        Self {
            backend,
            pending_notice,
            ..Self::new(table, Box::new(Silent))
        }
    }

    /// 枚举当前主机可用的音频输出设备；设了 `MW_MUTE` 时返回空列表避免探测声卡。
    pub fn list_output_devices() -> Vec<String> {
        if std::env::var_os("MW_MUTE").is_some() {
            return Vec::new();
        }
        mw_audio_out::list_output_devices()
    }

    /// 返回当前目标输出设备名；`None` 表示默认设备或无声测试后端。
    pub fn current_device(&self) -> Option<&str> {
        self.backend.current_device()
    }

    /// 切换音频输出设备；无声测试后端直接返回 `Ok(())`。
    pub fn switch_device(&mut self, device: Option<&str>) -> Result<(), String> {
        self.backend.switch_device(device)
    }

    /// 断线后按冷却间隔限频尝试自动重连；返回本次是否发起了重连尝试。
    pub fn poll_reconnect(&mut self) -> bool {
        self.backend.poll_reconnect()
    }

    /// 将设置中的总音量、六通道音量、失焦静音与全景声模式同步到混音器。
    pub fn apply_settings(&mut self, settings: &mw_ui::Settings) {
        self.sync_full_settings(settings);
    }

    /// 更新窗口聚焦状态，配合失焦静音开关生效。
    pub fn set_focused(&mut self, focused: bool) {
        self.mixer.set_focused(focused);
    }

    /// 取出一次性的后端状态提示（如音频设备断开、重连恢复或切换结果）。
    pub fn take_notice(&mut self) -> Option<String> {
        self.pending_notice
            .take()
            .or_else(|| self.backend.take_notice())
    }

    pub fn new(table: SoundTable, backend: Box<dyn Backend>) -> Self {
        let mut mixer = Mixer::new(table);
        naval::register(&mut mixer);
        notes::register(&mut mixer);
        music::register(&mut mixer);
        ambient::register(&mut mixer);
        materials::register(&mut mixer);
        horns::register(&mut mixer);
        Self {
            mixer,
            backend: AudioBackend::custom(backend),
            pending_notice: None,
            stepper: Stepper::default(),
            last_pos: None,
            was_ground: true,
            was_liquid: false,
            swim_dist: 0.0,
            fall_speed: 0.0,
            mining: mining::MiningSound::default(),
            weather: weather::WeatherSound::default(),
            horn: horn::HornSound::default(),
            jukebox: jukebox::JukeboxSound::default(),
            turbine: turbine::TurbineSound::default(),
            machines: machines::MachineSounds::default(),
            blast: blast::BlastSound::default(),
            naval: naval::NavalSound,
            notes: notes::NoteSound,
            music: music::MusicHost::default(),
            ambient: ambient::AmbientHost::default(),
            subtitles: subtitles::SubtitleHost::default(),
            last_vols: None,
            preview_cooldown_ms: 0,
            rung: 0,
        }
    }

    /// 读取当前活跃的无障碍实时音效字幕列表。
    pub fn subtitles(&self) -> &std::collections::VecDeque<mw_audio::SubtitleEntry> {
        self.subtitles.entries()
    }

    /// 吸收后端捕获的播放事件并推进字幕寿命。
    pub(super) fn flush_subtitles(&mut self, dt_ms: u32) {
        let played = self.backend.take_played();
        self.subtitles.ingest_and_advance(played, dt_ms);
    }

    #[cfg(test)]
    pub(super) fn record_subtitle_plays_for_test(
        &mut self,
        plays: Vec<mw_audio::Play>,
        dt_ms: u32,
    ) {
        self.subtitles.ingest_and_advance(plays, dt_ms);
    }

    #[cfg(test)]
    fn mixer_has_sound(&self, key: &str) -> bool {
        self.mixer.has_sound(key)
    }

    #[cfg(test)]
    pub(super) fn attach_tap_for_test(&mut self, tap: tap::TapHandle) {
        self.backend.set_tap_for_test(tap);
    }

    fn emit(&mut self, cue: Cue) {
        let played = self.mixer.emit(cue, &mut self.backend);
        self.backend.note_cue(&self.mixer, cue, played);
    }
}

#[cfg(all(test, feature = "factory"))]
mod spatial_tests;
#[cfg(all(test, feature = "factory"))]
mod tests;
