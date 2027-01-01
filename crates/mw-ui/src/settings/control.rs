//! 设置项与滑块/开关控件之间的映射。

mod set;

use super::audio::SoundChannel;
use super::threads::{thread_fraction, threads_at};
use super::{
    sim_distance_bounds, Field, GroundCover, ParticleDensity, SceneHintMode, Settings, ShaderTier,
    FPS_CAPS, MAX_THREADS, MAX_VIEW_CHUNKS,
};
use crate::keybinds::accessibility::HoldMode;

pub(super) fn audio_channel(f: Field) -> Option<SoundChannel> {
    match f {
        Field::AudioMusic => Some(SoundChannel::Music),
        Field::AudioAmbient => Some(SoundChannel::Ambient),
        Field::AudioBlocks => Some(SoundChannel::Blocks),
        Field::AudioMovement => Some(SoundChannel::Movement),
        Field::AudioCreatures => Some(SoundChannel::Creatures),
        Field::AudioUi => Some(SoundChannel::Ui),
        _ => None,
    }
}

const VIEW_SPAN: f32 = (MAX_VIEW_CHUNKS - 2) as f32;

fn view_fraction(v: u32) -> f32 {
    (v as f32 - 2.0) / VIEW_SPAN
}

fn view_at(t: f32) -> u32 {
    (2.0 + t * VIEW_SPAN).round() as u32
}

fn sim_fraction(v: u32, render_distance: u32) -> f32 {
    let (lo, hi) = sim_distance_bounds(render_distance);
    if hi <= lo {
        return 1.0;
    }
    ((v.clamp(lo, hi) - lo) as f32 / (hi - lo) as f32).clamp(0.0, 1.0)
}

fn sim_at(t: f32, render_distance: u32) -> u32 {
    let (lo, hi) = sim_distance_bounds(render_distance);
    if hi <= lo {
        return hi;
    }
    (lo as f32 + t * (hi - lo) as f32).round() as u32
}

/// 线程滑块的右端：至少 64，逻辑核更多的机器按核数。
pub(super) fn thread_slider_max() -> u32 {
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    (cores as u32).clamp(64, MAX_THREADS)
}

impl Settings {
    /// 该设置项是否为布尔开关。
    pub fn is_toggle(f: Field) -> bool {
        if let Field::Minimap(m) = f {
            return crate::settings::Minimap::is_toggle(m);
        }
        if let Field::LightGrid(l) = f {
            return l == crate::settings::LightField::On;
        }
        matches!(
            f,
            Field::Vsync
                | Field::Glow
                | Field::DepthBlur
                | Field::GlobalLight
                | Field::LampRayQuery
                | Field::ImprovedFog
                | Field::Occlusion
                | Field::BasicHorizon
                | Field::Upscale
                | Field::FrameGen
                | Field::ShowFps
                | Field::BushyLeaves
                | Field::LookPanel
                | Field::BuildGhostPreview
                | Field::AdvancedTips
                | Field::DevTools
                | Field::ThreadAuto
                | Field::MuteUnfocused
                | Field::Subtitles
                | Field::SpatialAudio
                | Field::Language
                | Field::SneakMode
                | Field::SprintMode
                | Field::InvertMouseY
                | Field::VehicleTilt
                | Field::BlastShake
                | Field::Comfort
                | Field::ReducedMotion
                | Field::SprintFov
                | Field::InvertPadY
                | Field::ToggleAttack
                | Field::ToggleUse
                | Field::PrivacyMode
                | Field::ShowLocatorBar
                | Field::KeepDeathHistory
                | Field::MapMark(_)
                | Field::MapInfo(_)
        )
    }

    /// 翻转布尔开关设置项。
    pub fn toggle(&mut self, f: Field) {
        match f {
            Field::Vsync => self.vsync = !self.vsync,
            Field::Glow => self.glow = !self.glow,
            Field::GlobalLight => self.global_light = !self.global_light,
            Field::LampRayQuery => self.lamp_ray_query = !self.lamp_ray_query,
            Field::ImprovedFog => self.improved_fog = !self.improved_fog,
            Field::DepthBlur => self.depth_blur = !self.depth_blur,
            Field::Occlusion => self.occlusion_culling = !self.occlusion_culling,
            Field::BasicHorizon => self.basic_horizon = !self.basic_horizon,
            Field::Upscale => self.upscale.toggle(),
            Field::FrameGen => self.upscale.toggle_generate(),
            Field::ShowFps => self.show_fps = !self.show_fps,
            Field::BushyLeaves => self.bushy_leaves = !self.bushy_leaves,
            Field::LookPanel => self.look_panel = !self.look_panel,
            Field::BuildGhostPreview => self.build_ghost_preview = !self.build_ghost_preview,
            Field::AdvancedTips => self.advanced_tips = !self.advanced_tips,
            Field::DevTools => self.dev_tools = !self.dev_tools,
            Field::ThreadAuto => self.thread_auto = !self.thread_auto,
            Field::MuteUnfocused => self.audio.mute_unfocused = !self.audio.mute_unfocused,
            Field::Subtitles => self.audio.subtitles = !self.audio.subtitles,
            Field::SpatialAudio => self.audio.spatial_mode = self.audio.spatial_mode.next(),
            Field::Language => {
                self.locale = if self.locale == crate::i18n::DEFAULT_LOCALE {
                    "en_us".to_owned()
                } else {
                    super::default_locale()
                };
            }
            Field::SneakMode
            | Field::SprintMode
            | Field::VehicleTilt
            | Field::BlastShake
            | Field::Comfort
            | Field::ReducedMotion
            | Field::SprintFov
            | Field::InvertMouseY
            | Field::InvertPadY
            | Field::ToggleAttack
            | Field::ToggleUse => self.flip_access(f),
            Field::PrivacyMode => self.privacy_mode = !self.privacy_mode,
            Field::ShowLocatorBar => self.show_locator_bar = !self.show_locator_bar,
            Field::KeepDeathHistory => self.keep_death_history = !self.keep_death_history,
            Field::MapMark(m) => self.map_marks.flip(m),
            Field::Minimap(m) => self.minimap.toggle(m),
            Field::MapInfo(i) => self.map_info.flip(i),
            Field::LightGrid(l) => self.light_grid.toggle(l),
            _ => {}
        }
    }

    /// 滑块位置，0 至 1。开关返回 0 或 1。
    pub fn fraction(&self, f: Field) -> f32 {
        if let Some(ch) = audio_channel(f) {
            return self.audio.channel_volume(ch);
        }
        if let Some(t) = self.upscale.fraction(f).or_else(|| {
            self.appearance
                .fraction(f)
                .or_else(|| self.pack_fraction(f))
        }) {
            return t;
        }
        match f {
            Field::RenderDistance => view_fraction(self.render_distance),
            Field::DetailDistance => view_fraction(self.detail_distance),
            Field::SimulationDistance => {
                sim_fraction(self.simulation_distance, self.render_distance)
            }
            Field::Fov => (self.fov - 50.0) / 60.0,
            Field::Sensitivity => (self.sensitivity - 0.1) / 2.9,
            Field::GuiScale => self.gui_scale.round().clamp(0.0, 3.0) / 3.0,
            Field::Volume => self.master_volume,
            Field::MuteUnfocused => self.audio.mute_unfocused as u8 as f32,
            Field::Subtitles => self.audio.subtitles as u8 as f32,
            Field::MusicGap => {
                (self
                    .audio
                    .music_gap_secs
                    .min(super::audio::MAX_MUSIC_GAP_SECS) as f32)
                    / super::audio::MAX_MUSIC_GAP_SECS as f32
            }
            Field::SpatialAudio => self.audio.spatial_mode.fraction(),
            Field::Vsync => self.vsync as u8 as f32,
            Field::Glow => self.glow as u8 as f32,
            Field::GlobalLight => self.global_light as u8 as f32,
            Field::LampRayQuery => self.lamp_ray_query as u8 as f32,
            Field::ImprovedFog => self.improved_fog as u8 as f32,
            Field::DepthBlur => self.depth_blur as u8 as f32,
            Field::Occlusion => self.occlusion_culling as u8 as f32,
            Field::BasicHorizon => self.basic_horizon as u8 as f32,
            Field::Shaders => self.shaders.fraction(),
            Field::GraphicsBackend => self.graphics_backend.fraction(),
            Field::GroundCover => self.ground_cover.fraction(),
            Field::Particles => self.particles.fraction(),
            Field::SceneHints => self.scene_hints.fraction(),
            Field::FpsCap => {
                let i = FPS_CAPS
                    .iter()
                    .position(|c| *c == self.fps_cap)
                    .unwrap_or(FPS_CAPS.len() - 1);
                i as f32 / (FPS_CAPS.len() - 1) as f32
            }
            Field::ShowFps => self.show_fps as u8 as f32,
            Field::BushyLeaves => self.bushy_leaves as u8 as f32,
            Field::LookPanel => self.look_panel as u8 as f32,
            Field::BuildGhostPreview => self.build_ghost_preview as u8 as f32,
            Field::AdvancedTips => self.advanced_tips as u8 as f32,
            Field::DevTools => self.dev_tools as u8 as f32,
            Field::ThreadAuto => self.thread_auto as u8 as f32,
            Field::SimThreads => thread_fraction(self.sim_threads),
            Field::ChunkThreads => thread_fraction(self.chunk_threads),
            Field::Language => (self.locale == "en_us") as u8 as f32,
            Field::SneakMode => (self.accessibility.sneak_mode == HoldMode::Toggle) as u8 as f32,
            Field::SprintMode => (self.accessibility.sprint_mode == HoldMode::Toggle) as u8 as f32,
            Field::VehicleTilt
            | Field::BlastShake
            | Field::Comfort
            | Field::ReducedMotion
            | Field::SprintFov
            | Field::InvertMouseY
            | Field::InvertPadY
            | Field::ToggleAttack
            | Field::ToggleUse => (self.access_value(f) == Some(true)) as u8 as f32,
            Field::PrivacyMode => self.privacy_mode as u8 as f32,
            Field::ShowLocatorBar => self.show_locator_bar as u8 as f32,
            Field::KeepDeathHistory => self.keep_death_history as u8 as f32,
            Field::MapMark(m) => self.map_marks.shows(m) as u8 as f32,
            Field::Minimap(m) => self.minimap.fraction(m),
            Field::MapInfo(i) => self.map_info.on(i) as u8 as f32,
            Field::LightGrid(l) => self.light_grid.fraction(l),
            Field::StickDeadzone => (self.accessibility.stick_deadzone / 0.5).clamp(0.0, 1.0),
            Field::TriggerThreshold => {
                ((self.accessibility.trigger_threshold - 0.1) / 0.85).clamp(0.0, 1.0)
            }
            Field::AudioMusic
            | Field::AudioAmbient
            | Field::AudioBlocks
            | Field::AudioMovement
            | Field::AudioCreatures
            | Field::AudioUi
            | Field::RenderScale
            | Field::Upscale
            | Field::UpscaleMethod
            | Field::FrameGen
            | Field::Sharpness
            | Field::UiStyle
            | Field::UiBrightness
            | Field::BlockPack
            | Field::TextureSize => unreachable!("handled above"),
        }
    }
}
