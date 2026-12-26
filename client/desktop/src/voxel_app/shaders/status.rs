//! 每帧检查超分是否生效，提示回退并给 F3 显示实际使用的算法。

use super::{method, Play, UpscaleMethod};
use crate::render_host::HostUpscaleMethod;
use mw_ui::settings::{NeuralModel, UpscaleSettings};

fn lab_upscale_active() -> bool {
    #[cfg(feature = "lab")]
    {
        crate::lab::upscale::active()
    }
    #[cfg(not(feature = "lab"))]
    {
        false
    }
}

impl Play {
    /// 非实验对比模式下，按玩家设置向渲染器同步装卸神经修正网络（V1 / V2）。
    pub(super) fn sync_neural_upscaler(&mut self, u: UpscaleSettings) {
        if lab_upscale_active() {
            return;
        }
        let desired = u.neural_active().then_some(u.neural_model);
        let changed = match self.gpu.as_wgpu_mut() {
            Some(wgpu) => {
                crate::neural_upscale::sync(wgpu, &mut self.shaders.installed_neural, desired)
            }
            None if self.shaders.installed_neural != desired => {
                self.shaders.installed_neural = desired;
                true
            }
            None => false,
        };
        if changed {
            self.shaders.neural_warned = false;
        }
    }

    /// 每帧看一眼超分有没有启用失败。只在玩家自己打开时提示，且只提示一次；
    /// 设置保留，换台电脑或驱动后仍可用。
    pub(in crate::voxel_app) fn watch_quality(&mut self) {
        if crate::fast_raster::enabled() {
            return;
        }
        let settings = &self.vui.ui.ui.settings;
        let fixed = settings.upscale.fixed_half_scale();
        let asked = fixed || settings.upscale.temporal == Some(true);
        let automatic = !fixed && settings.upscale.scale.is_none();
        if automatic && !self.shaders.unavailable && self.gpu.render_size().1.is_some() {
            self.shaders.unavailable = true;
            self.apply_quality();
            return;
        }
        // 玩家自己选了比例时的耗时说明不了原生分辨率有多慢。
        let slow = |ms| automatic && self.shaders.auto.observe(ms);
        if self.gpu.gpu_ms().is_some_and(slow) {
            self.apply_quality();
            return;
        }
        let requested = method(settings);
        let temporal = settings.upscale.temporal();
        let neural_active = settings.upscale.neural_active() && !lab_upscale_active();
        let neural_failed = neural_active
            && self
                .gpu
                .as_wgpu()
                .is_none_or(|wgpu| wgpu.upscaler_problem().is_some());
        if neural_failed {
            if !self.shaders.neural_warned {
                self.shaders.neural_warned = true;
                self.set_notice(mw_ui::i18n::tr("desk.upscale.neural_unavailable"));
            }
        } else {
            self.shaders.neural_warned = false;
        }
        let used = self.gpu.upscale_method();
        let refused = temporal && self.gpu.upscale_refused().is_some();
        let notice = match (requested, used) {
            (UpscaleMethod::Ai, Some(HostUpscaleMethod::Own)) if refused => {
                Some("desk.upscale.ai_unavailable")
            }
            (UpscaleMethod::XessSr, _) if refused => Some("desk.upscale.xess_unavailable"),
            _ => None,
        };
        if let Some(key) = notice {
            if self.shaders.refusal_shown != Some(requested) {
                self.shaders.refusal_shown = Some(requested);
                self.set_notice(mw_ui::i18n::tr(key));
            }
        } else {
            self.shaders.refusal_shown = None;
        }
        if !asked || self.shaders.warned || self.gpu.render_size().1.is_none() {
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
        } else if u.neural_active() {
            match self.gpu.as_wgpu() {
                Some(wgpu) if wgpu.external_upscaling() => match u.neural_model {
                    NeuralModel::V2 => "neural_v2",
                    NeuralModel::V1 => "neural_v1",
                },
                Some(wgpu) if wgpu.upscaler_problem().is_some() => "neural_fallback",
                None => "neural_fallback",
                Some(_) => "waiting",
            }
        } else {
            match self.gpu.upscale_method() {
                Some(HostUpscaleMethod::Ai) => "ai",
                Some(HostUpscaleMethod::XessSr) => "xess",
                Some(HostUpscaleMethod::Own)
                    if u.ai_active() && self.gpu.upscale_refused().is_some() =>
                {
                    "ai_fallback"
                }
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
