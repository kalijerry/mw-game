//! 把滑块位置写回设置项。
use super::*;
use crate::settings::GraphicsBackend;

impl Settings {
    /// 按 0..=1 的滑块比例写入设置值（按步长取整）。
    pub fn set_fraction(&mut self, f: Field, t: f32) {
        let t = t.clamp(0.0, 1.0);
        if let Some(ch) = audio_channel(f) {
            self.audio.set_channel_volume(ch, (t * 20.0).round() / 20.0);
            return;
        } else if self.set_routed(f, t) {
            return;
        }
        match f {
            Field::RenderDistance => {
                self.render_distance = view_at(t);
                let (lo, hi) = sim_distance_bounds(self.render_distance);
                self.simulation_distance = self.simulation_distance.clamp(lo, hi);
            }
            Field::DetailDistance => self.detail_distance = view_at(t),
            Field::SimulationDistance => {
                self.simulation_distance = sim_at(t, self.render_distance);
            }
            Field::Fov => self.fov = (50.0 + t * 60.0).round(),
            Field::Sensitivity => self.sensitivity = ((0.1 + t * 2.9) * 20.0).round() / 20.0,
            Field::GuiScale => self.gui_scale = (t * 3.0).round(), // 自动、1×、2×、3×
            Field::Volume => self.master_volume = (t * 20.0).round() / 20.0,
            Field::MusicGap => {
                let max = crate::settings::audio::MAX_MUSIC_GAP_SECS;
                self.audio.music_gap_secs = ((t * max as f32 / 5.0).round() as u32 * 5).min(max);
            }
            Field::GraphicsBackend if GraphicsBackend::CHOICES.len() > 1 => {
                self.graphics_backend = GraphicsBackend::at(t);
            }
            Field::Shaders => {
                self.shaders = ShaderTier::at(t);
                self.upscale.needs_smoothing = self.shaders.needs_smoothing();
            }
            Field::GroundCover => self.ground_cover = GroundCover::at(t),
            Field::Particles => self.particles = ParticleDensity::at(t),
            Field::SceneHints => self.scene_hints = SceneHintMode::at(t),
            Field::FpsCap => {
                let i = (t * (FPS_CAPS.len() - 1) as f32).round() as usize;
                self.fps_cap = FPS_CAPS[i];
            }
            Field::StickDeadzone => {
                self.accessibility.stick_deadzone = ((t * 0.5) * 100.0).round() / 100.0;
            }
            Field::TriggerThreshold => {
                self.accessibility.trigger_threshold = ((0.1 + t * 0.85) * 100.0).round() / 100.0;
            }
            Field::SimThreads => self.sim_threads = threads_at(t),
            Field::ChunkThreads => self.chunk_threads = threads_at(t),
            Field::GraphicsBackend
            | Field::Vsync
            | Field::Glow
            | Field::GlobalLight
            | Field::ImprovedFog
            | Field::DepthBlur
            | Field::Occlusion
            | Field::BasicHorizon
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
            | Field::MapMark(_)
            | Field::MapInfo(_)
            | Field::PrivacyMode
            | Field::ShowLocatorBar
            | Field::KeepDeathHistory => {}
            Field::Minimap(m) => self.minimap.set(m, t),
            Field::LightGrid(l) => self.light_grid.set(l, t),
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
