//! 光影档位、渲染比例与超分。
//!
//! 光影档位：开局按设置或启动参数选，游戏里改设置当场换。启用不了时退回低一档并提示；
//! 若非启动参数临时指定，则同步写回设置以免下次启动重复失败。

mod host;
mod picture;
mod quality;
mod start;
mod status;

use self::host::settle_host;
pub(super) use start::{startup_tier, Starting};

#[cfg(not(target_os = "android"))]
use super::auto_scale::AutoScale;
#[cfg(target_os = "android")]
use super::mobile_scale::MobileScale as AutoScale;
use super::Play;
use crate::voxel_view as view;
use mw_graphics::{voxel::pack::Tier, Renderer};
use mw_ui::settings::{Settings, ShaderTier};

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
    /// 这次运行里超分用不了，“自动”比例不再降，否则只剩发糊的普通放大。
    unavailable: bool,
    /// “自动”渲染比例的判断。
    auto: AutoScale,
}

/// 设置里的档位对应哪一档着色器。
fn tier(setting: ShaderTier) -> Tier {
    match setting {
        ShaderTier::Basic => Tier::Baseline,
        ShaderTier::Low => Tier::Low,
        ShaderTier::Medium => Tier::Medium,
        ShaderTier::High => Tier::High,
        ShaderTier::Top => Tier::Top,
        ShaderTier::Cinema => Tier::Cinema,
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

/// 基础档以上正占着多少窗口像素的显存；别的档为 0。
fn held(gpu: &mut Renderer) -> u64 {
    match gpu.voxels().is_some_and(|(v, _)| v.smoothed()) {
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
        Tier::Cinema => ShaderTier::Cinema,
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
            // 换到不比现在更费显存的档，旧的那份会还掉，不用再试占一整份。
            let taken = gpu
                .voxels()
                .filter(|(v, _)| v.smoothed())
                .map(|(v, _)| v.tier().layered());
            let mut roomy = self.shaders.roomy;
            // 换档会丢掉单项覆盖，先记下新请求，免得着色器编两次。
            let settings = &self.vui.ui.ui.settings;
            let forced = self.shaders.forced && self.shaders.setting == settings.shaders;
            picture::stage(gpu, settings, tier(settings.shaders), forced);
            let (settled, persist) = self
                .shaders
                .sync_tier(&mut self.vui.ui.ui.settings, |want| {
                    let got = settle(gpu, want, |gpu, step| match taken {
                        Some(layered) if layered || !step.layered() => Ok(()),
                        _ => gpu.room_for_tier(step),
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
            let got = settle(gpu, ShaderTier::Basic, Renderer::room_for_tier);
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
        let setting = crate::global_light::wanted(&self.vui.ui.ui.settings);
        let Some(gpu) = self.gpu.as_wgpu_mut() else {
            return;
        };
        if let Some(key) = crate::global_light::take_notice(gpu, setting) {
            self.set_notice(mw_ui::i18n::tr(key));
        }
    }
}

#[cfg(test)]
mod tests;
