//! 每帧检查超分是否生效，提示回退并给 F3 显示实际使用的算法。

use super::Play;
use crate::render_host::HostUpscaleMethod;

impl Play {
    #[cfg(target_os = "android")]
    pub(in crate::voxel_app) fn reset_mobile_scale_observation(&mut self) {
        self.shaders.auto.reset_observation();
    }

    /// 每帧看一眼超分有没有启用失败。只在玩家自己打开时提示，且只提示一次；
    /// 设置保留，换台电脑或驱动后仍可用。
    pub(in crate::voxel_app) fn watch_quality(&mut self) {
        if self.render_completion.pending.is_some() {
            // 在收回本帧计时后再决定是否重建画质资源。
            return;
        }
        let settings = &mut self.vui.ui.ui.settings;
        if crate::fast_raster::enabled() {
            settings.upscale.active_method = None;
            return;
        }
        let actual = self.gpu.upscale_method();
        settings.upscale.active_method = actual.map(HostUpscaleMethod::choice);
        if !self.shaders.warned
            && settings.upscale.temporal()
            && actual == Some(HostUpscaleMethod::General)
            && matches!(
                self.gpu.startup_upscale(),
                HostUpscaleMethod::Nss | HostUpscaleMethod::XessSr
            )
        {
            self.shaders.warned = true;
            self.set_notice(mw_ui::i18n::tr("desk.upscale.fallback_general"));
            return;
        }
        let asked = settings.upscale.temporal == Some(true);
        let automatic = settings.upscale.scale.is_none();
        let (render, problem) = self.gpu.render_size();
        if automatic && !self.shaders.unavailable && problem.is_some() {
            self.shaders.unavailable = true;
            self.apply_quality();
            return;
        }
        if automatic && !self.shaders.unavailable {
            let playing = actual.is_some() && !self.pacer.background() && !self.vui.ui.paused();
            let ms = if playing { self.gpu.gpu_ms() } else { None };
            if self.shaders.auto.observe(
                std::time::Instant::now(),
                render,
                self.game.active_dimension().as_str(),
                ms,
            ) {
                self.apply_quality();
                return;
            }
        }
        if !asked || self.shaders.warned || problem.is_none() {
            return;
        }
        self.shaders.warned = true;
        self.set_notice(mw_ui::i18n::tr("desk.upscale.unavailable"));
    }

    /// F3 里的一行：场景实际绘制的尺寸，以及超分是否真的在用。
    pub(in crate::voxel_app) fn resolution_line(&self) -> String {
        let ([w, h], problem) = self.gpu.render_size();
        let u = &self.vui.ui.ui.settings.upscale;
        let state = if crate::fast_raster::enabled() {
            "off"
        } else {
            match self.gpu.upscale_method() {
                Some(HostUpscaleMethod::Ai) => "ai",
                Some(HostUpscaleMethod::XessSr) => "xess",
                Some(HostUpscaleMethod::Nss)
                    if std::env::var("MW_NSS_QUALITY").as_deref() == Ok("high") =>
                {
                    "nss"
                }
                Some(HostUpscaleMethod::Nss) => "nss_mid",
                Some(HostUpscaleMethod::Own) => "own",
                Some(HostUpscaleMethod::General) => "on",
                None if problem.is_some() => "failed",
                None if u.temporal() => "waiting",
                None => "off",
            }
        };
        mw_ui::i18n::tr_args(
            "desk.hud.dbg_scene",
            &[
                ("w", &w.to_string()),
                ("h", &h.to_string()),
                ("up", &mw_ui::i18n::tr(&format!("desk.hud.upscale.{state}"))),
            ],
        )
    }
}
