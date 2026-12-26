//! 光影档位、渲染比例与超分。
//!
//! 光影档位：开局按设置或启动参数选，游戏里改设置当场换。启用不了时退回低一档并提示；
//! 若非启动参数临时指定，则同步写回设置以免下次启动重复失败。

mod host;
mod start;
mod status;

use self::host::{from_host_tier, settle_host, to_host_upscale};
pub(super) use start::{startup_tier, Starting};

use super::Play;
use crate::render_host::HostQuality;
use crate::voxel_view as view;
use mw_graphics::{voxel::pack::Tier, Quality, Renderer, UpscaleMethod};
use mw_ui::settings::{self, Settings, ShaderTier};

/// 设置里最近一次应用过的光影选择。`--low` 这类参数只管开局，不改设置，
/// 所以要记住设置本身的值，改别的选项时才不会把它换掉。
pub(super) struct Shaders {
    setting: ShaderTier,
    /// 本次开局是否由命令行参数临时指定光影档位。
    forced: bool,
    /// 开局时想用的档位没能启用，实际用的是这一档，还没告诉玩家。
    settled: Option<ShaderTier>,
    /// 低档以上已经在多少像素的窗口下查过显存并占上了。
    roomy: u64,
    /// 已经提示过超分用不了，重新打开超分前不再提示。
    warned: bool,
    /// 已经提示过神经修正超分不可用。
    neural_warned: bool,
    /// 当前装在渲染器上的神经修正模型版本。
    pub(super) installed_neural: Option<settings::NeuralModel>,
    /// 已经提示过所选的超分方式用不了。
    refusal_shown: Option<UpscaleMethod>,
    /// 这次运行里超分用不了，“自动”比例不再降，否则只剩发糊的普通放大。
    unavailable: bool,
    /// “自动”渲染比例的判断。
    auto: super::auto_scale::AutoScale,
}

/// 设置里的档位对应哪一档着色器。
fn tier(setting: ShaderTier) -> Tier {
    match setting {
        ShaderTier::Basic => Tier::Baseline,
        ShaderTier::Low => Tier::Low,
        ShaderTier::Medium => Tier::Medium,
        ShaderTier::High => Tier::High,
        ShaderTier::Top => Tier::Top,
    }
}

pub(super) fn report(e: &str) {
    crate::diag::log(mw_telemetry::Level::Error, "voxel_app", e);
    eprintln!("{e}");
}

/// `want` 启用不了时依次退到哪几档；最低档兜底。
fn steps(want: ShaderTier) -> Vec<ShaderTier> {
    let all = ShaderTier::ALL.into_iter().rev();
    all.skip_while(|&t| t != want).collect()
}

/// 低档以上正占着多少窗口像素的显存；别的档为 0。
fn held(gpu: &mut Renderer) -> u64 {
    match gpu.voxels().is_some_and(|(v, _)| v.layered()) {
        true => gpu.window_pixels(),
        false => 0,
    }
}

/// 换到 `want`，不行就一档档往下退。返回实际用上的。`room` 查低档以上的显存够不够。
fn settle(
    gpu: &mut Renderer,
    want: ShaderTier,
    room: impl Fn(&Renderer, Tier) -> Result<(), String>,
) -> ShaderTier {
    for step in steps(want) {
        let fits = match step {
            step if step.needs_smoothing() => room(gpu, tier(step)),
            _ => Ok(()),
        };
        match fits.and_then(|()| view::set_shaders(gpu, tier(step))) {
            Ok(()) => return step,
            Err(e) => report(&e),
        }
    }
    ShaderTier::Basic
}

/// 渲染器的着色器档位在设置里叫什么。
fn named(tier: Tier) -> ShaderTier {
    match tier {
        Tier::Baseline => ShaderTier::Basic,
        Tier::Low => ShaderTier::Low,
        Tier::Medium => ShaderTier::Medium,
        Tier::High => ShaderTier::High,
        Tier::Top => ShaderTier::Top,
    }
}

/// 设置里的超分方式对应渲染器的哪种算法。
pub(super) fn method(settings: &Settings) -> UpscaleMethod {
    if crate::fast_raster::enabled() {
        return UpscaleMethod::Own;
    }
    match settings.upscale.method() {
        settings::UpscaleMethod::Ai => UpscaleMethod::Ai,
        settings::UpscaleMethod::General | settings::UpscaleMethod::Neural => {
            UpscaleMethod::General
        }
        settings::UpscaleMethod::Own => UpscaleMethod::Own,
        settings::UpscaleMethod::XessSr => UpscaleMethod::XessSr,
    }
}

impl Shaders {
    /// 同步设置里的光影档位。返回 `(回退后的档位, 是否应写回 settings.json)`。
    fn sync_tier(
        &mut self,
        settings: &mut Settings,
        switch: impl FnOnce(ShaderTier) -> ShaderTier,
    ) -> (Option<ShaderTier>, bool) {
        if let Some(got) = self.settled.take() {
            if !self.forced {
                settings.shaders = got;
                self.setting = got;
                return (Some(got), true);
            }
            return (Some(got), false);
        }
        let want = settings.shaders;
        if want != self.setting {
            self.forced = false;
            let got = switch(want);
            if got != want {
                settings.shaders = got;
                self.setting = got;
                return (Some(got), true);
            }
            self.setting = want;
        }
        (None, false)
    }
}

impl Play {
    /// 设置里的光影改了就当场换，世界不重新加载。启用失败时同步写回可用档位。
    pub(super) fn apply_shaders(&mut self) {
        if crate::fast_raster::enabled() {
            return;
        }
        if let Some(gpu) = self.gpu.as_wgpu_mut() {
            // 在低档以上的几档之间换，旧的那份会还掉，不用再试占一整份。
            let taken = held(gpu) > 0;
            let mut roomy = self.shaders.roomy;
            let (settled, persist) = self
                .shaders
                .sync_tier(&mut self.vui.ui.ui.settings, |want| {
                    let got = settle(gpu, want, |gpu, step| match taken {
                        true => Ok(()),
                        false => gpu.room_for_layered(step),
                    });
                    roomy = held(gpu);
                    got
                });
            self.shaders.roomy = roomy;
            if persist {
                self.save_settings_now();
            }
            if let Some(got) = settled {
                self.tell_fallback(got);
            }
            return;
        }
        if !self.gpu.capabilities().shader_tiers {
            return;
        }
        let gpu = self.gpu.as_mut();
        let (settled, persist) = self
            .shaders
            .sync_tier(&mut self.vui.ui.ui.settings, |want| settle_host(gpu, want));
        if persist {
            self.save_settings_now();
        }
        if let Some(got) = settled {
            self.tell_fallback(got);
        }
    }

    /// 想用的档位没能启用，告诉玩家改用的是 `got`。
    fn tell_fallback(&mut self, got: ShaderTier) {
        self.set_notice(mw_ui::i18n::tr(match got {
            ShaderTier::High => "desk.shaders.top_failed",
            ShaderTier::Medium => "desk.shaders.failed_medium",
            ShaderTier::Low => "desk.shaders.failed_low",
            _ => "desk.shaders.failed",
        }));
    }

    /// 窗口变大后低档以上要更多显存，不够时退回最低档。只查多出来的部分，
    /// 缩回去不用再查。
    pub(super) fn recheck_room(&mut self) {
        let Some(gpu) = self.gpu.as_wgpu_mut() else {
            return;
        };
        let pixels = held(gpu);
        if pixels <= self.shaders.roomy {
            return;
        }
        if let Err(e) = gpu.room_to_grow(self.shaders.roomy) {
            report(&e);
            let got = settle(gpu, ShaderTier::Basic, Renderer::room_for_layered);
            if self.shaders.setting.needs_smoothing() {
                if !self.shaders.forced {
                    self.vui.ui.ui.settings.shaders = got;
                    self.shaders.setting = got;
                    self.save_settings_now();
                }
                self.tell_fallback(got);
            }
            return;
        }
        self.shaders.roomy = pixels;
    }

    /// 按过 F3+J 后写明全局光照现在开没开。
    pub(super) fn tell_light_flip(&mut self) {
        let setting = self.vui.ui.ui.settings.global_light;
        let Some(gpu) = self.gpu.as_wgpu_mut() else {
            return;
        };
        if let Some(key) = crate::global_light::take_notice(gpu, setting) {
            self.set_notice(mw_ui::i18n::tr(key));
        }
    }

    /// 光晕、渲染比例和超分交给渲染宿主（统一覆盖 `wgpu` 与原生 `Metal`）。
    pub(super) fn apply_quality(&mut self) {
        if crate::fast_raster::enabled() {
            crate::global_light::set(false);
            self.gpu.remove_frame_generator();
            if let Some(e) = self.gpu.apply_quality(host::FAST_RASTER).glow_error {
                report(&e);
            }
            return;
        }
        let glow = self.vui.ui.ui.settings.glow;
        let depth_blur = self.vui.ui.ui.settings.shows_depth_blur();
        let wants_gen = self.wants_generation();
        let size = self.window.inner_size().into();
        let traced = self.vui.ui.ui.settings.global_light;
        let requested_method = method(&self.vui.ui.ui.settings);
        crate::global_light::set(traced);
        // 按实际启用的档位算，启动参数指定的也算在内。
        let tier = from_host_tier(self.gpu.active_tier());
        let layered = self.gpu.is_layered();
        let s = &mut self.vui.ui.ui.settings;
        s.upscale.auto_scale = (self.shaders.auto).choose(size, tier, !self.shaders.unavailable);
        // 低档以上没有多重采样，玩家没选过时替他打开时域抗锯齿。
        s.upscale.needs_smoothing = layered;
        let u = s.upscale;
        let glow = glow || u.neural_active();
        #[cfg(feature = "lab")]
        let glow = crate::lab::upscale::glow(glow);
        // 插帧要用超分的运动信息，测试时临时打开插帧也要它。
        let temporal = u.temporal() || wants_gen;
        self.shaders.warned &= u.temporal();
        self.sync_neural_upscaler(u);
        let quality = Quality {
            scale: f32::from(u.scale()) / 100.,
            temporal,
            sharpness: u.sharpness(),
            method: requested_method,
        };
        #[cfg(feature = "lab")]
        let quality = crate::lab::upscale::quality(quality);
        let outcome = self.gpu.apply_quality(HostQuality {
            scale: quality.scale,
            temporal: quality.temporal,
            sharpness: quality.sharpness,
            method: to_host_upscale(quality.method),
            glow,
            depth_blur,
        });
        if let Some(e) = outcome.glow_error {
            self.vui.ui.ui.settings.glow = false;
            crate::diag::log(mw_telemetry::Level::Error, "voxel_app", &e);
            self.set_notice(mw_ui::i18n::tr("desk.glow.failed"));
        }
        self.apply_generation();
    }
}

#[cfg(test)]
mod tests;
