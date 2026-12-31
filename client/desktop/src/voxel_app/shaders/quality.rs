//! 画质、超分和镜头设置交给渲染端（从 `shaders.rs` 拆分）。

use super::host::{self, from_host_tier};
use super::{picture, report};
use crate::render_host::HostQuality;
use crate::voxel_app::Play;

impl Play {
    /// 光晕、渲染比例和超分交给渲染宿主（统一覆盖 `wgpu` 与原生 `Metal`）。
    pub(in crate::voxel_app) fn apply_quality(&mut self) {
        if crate::fast_raster::enabled() {
            crate::global_light::set(false);
            if let Some(gpu) = self.gpu.as_wgpu_mut() {
                picture::clear(gpu);
            }
            self.gpu.remove_frame_generator();
            crate::far_view::allow_basic(false);
            let outcome = self.gpu.apply_quality(HostQuality {
                occlusion: self.vui.ui.ui.settings.occlusion_culling,
                ..host::FAST_RASTER
            });
            if let Some(e) = outcome.glow_error {
                report(&e);
            }
            self.occlusion_failed(outcome.occlusion_error);
            return;
        }
        let glow = self.vui.ui.ui.settings.glow;
        let depth_blur = self.vui.ui.ui.settings.shows_depth_blur();
        let wants_gen = self.wants_generation();
        let size = self.window.inner_size().into();
        let traced = crate::global_light::wanted(&self.vui.ui.ui.settings);
        crate::global_light::set(traced);
        crate::far_view::allow_basic(self.vui.ui.ui.settings.basic_horizon);
        // 按实际启用的档位算，启动参数指定的也算在内。
        let tier = from_host_tier(self.gpu.active_tier());
        let smoothing = self.gpu.needs_smoothing();
        let s = &mut self.vui.ui.ui.settings;
        // 基础档以上没有多重采样，玩家没选过时替他打开时域抗锯齿。
        s.upscale.needs_smoothing = smoothing;
        let automatic = s.upscale.scale.is_none()
            && s.upscale.temporal()
            && !self.shaders.unavailable
            && self.gpu.capabilities().upscale;
        s.upscale.auto_scale = self.shaders.auto.choose(size, tier, automatic);
        let u = s.upscale;
        // 插帧要用超分的运动信息，测试时临时打开插帧也要它。
        let temporal = u.temporal() || wants_gen;
        self.shaders.warned &= u.temporal();
        let quality = HostQuality {
            scale: f32::from(u.scale()) / 100.,
            temporal,
            sharpness: u.sharpness(),
            glow,
            depth_blur,
            improved_fog: s.improved_fog,
            occlusion: s.occlusion_culling,
        };
        #[cfg(feature = "lab")]
        let quality = crate::lab::upscale::quality(quality);
        let outcome = self.gpu.apply_quality(quality);
        if let Some(e) = outcome.glow_error {
            self.vui.ui.ui.settings.glow = false;
            crate::diag::log(mw_telemetry::Level::Error, "voxel_app", &e);
            self.set_notice(mw_ui::i18n::tr("desk.glow.failed"));
        }
        self.occlusion_failed(outcome.occlusion_error);
        self.apply_picture();
        self.apply_generation();
    }

    /// 单项画质和镜头偏好。原生 Metal 后端还没有这些能力，跳过。
    fn apply_picture(&mut self) {
        let Some(gpu) = self.gpu.as_wgpu_mut() else {
            return;
        };
        let settings = &self.vui.ui.ui.settings;
        if let Err(e) = picture::sync(gpu, settings, self.shaders.forced) {
            report(&e);
        }
    }

    /// 遮挡剔除装不上时关掉设置，并告诉玩家。
    fn occlusion_failed(&mut self, error: Option<String>) {
        let Some(e) = error else {
            return;
        };
        self.vui.ui.ui.settings.occlusion_culling = false;
        report(&e);
        self.set_notice(mw_ui::i18n::tr("desk.occlusion.failed"));
        self.save_settings_now();
    }
}
