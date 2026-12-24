//! 原生 Metal 渲染宿主的光影档位、MetalFX 超分与帧生成状态映射。
//!
//! 纯映射函数跨平台编译并由单测覆盖；涉及 `mw_metal::Renderer` 的运行时状态
//! 仅在 macOS 目标启用。

use super::{
    HostCapabilities, HostGenerationMode, HostGenerationState, HostPresented, HostQuality,
    HostQualityOutcome, HostShaderTier, HostUpscaleMethod,
};
use mw_metal::{GenerationMode, GenerationState, MetalReport, PresentedCounts, Tier, UpscaleMode};

/// 按 `MetalReport` 声明当前 Metal 宿主已支持的可选能力集合。
pub(super) fn capabilities(report: &MetalReport) -> HostCapabilities {
    HostCapabilities {
        shader_tiers: true,
        upscale: report.metalfx_temporal || report.metalfx_spatial,
        framegen: report.metalfx_frame_interpolation,
        ..HostCapabilities::baseline()
    }
}

pub(super) fn map_tier_to_metal(tier: HostShaderTier) -> Tier {
    match tier {
        HostShaderTier::Baseline => Tier::Baseline,
        HostShaderTier::Low => Tier::Low,
        HostShaderTier::Medium => Tier::Medium,
        HostShaderTier::High => Tier::High,
        HostShaderTier::Top => Tier::Top,
    }
}

pub(super) fn map_tier_from_metal(tier: Tier) -> HostShaderTier {
    match tier {
        Tier::Baseline => HostShaderTier::Baseline,
        Tier::Low => HostShaderTier::Low,
        Tier::Medium => HostShaderTier::Medium,
        Tier::High => HostShaderTier::High,
        Tier::Top => HostShaderTier::Top,
    }
}

pub(super) fn map_gen_mode_to_metal(mode: HostGenerationMode) -> GenerationMode {
    match mode {
        HostGenerationMode::Auto => GenerationMode::Auto,
        HostGenerationMode::Paused => GenerationMode::Paused,
        HostGenerationMode::Always => GenerationMode::Always,
    }
}

pub(super) fn map_gen_state_from_metal(state: GenerationState) -> HostGenerationState {
    match state {
        GenerationState::Running => HostGenerationState::Running,
        GenerationState::Starting => HostGenerationState::Starting,
        GenerationState::Slow => HostGenerationState::Slow,
        GenerationState::Struggling => HostGenerationState::Struggling,
        GenerationState::NoMotion => HostGenerationState::NoMotion,
        GenerationState::Paused => HostGenerationState::Paused,
        GenerationState::Full => HostGenerationState::Full,
    }
}

pub(super) fn map_presented_from_metal(p: PresentedCounts) -> HostPresented {
    HostPresented {
        real: p.real,
        generated: p.generated,
    }
}

/// 将桌面端 [`HostQuality`] 解析为 MetalFX 的 `(render_scale, UpscaleMode, 可选拒绝/回退说明)`。
pub(super) fn resolve_upscale_request(
    q: &HostQuality,
    report: &MetalReport,
) -> (f32, UpscaleMode, Option<String>) {
    if !q.temporal {
        return (1.0, UpscaleMode::Off, None);
    }
    let scale = q.scale.clamp(0.35, 1.0);
    match q.method {
        HostUpscaleMethod::Ai => {
            if report.metalfx_temporal {
                (scale, UpscaleMode::MetalFxTemporal, None)
            } else if report.metalfx_spatial {
                (
                    scale,
                    UpscaleMode::MetalFxSpatial,
                    Some("当前设备不支持 MetalFX 时域超分，已回退到空间超分".into()),
                )
            } else {
                (
                    1.0,
                    UpscaleMode::Off,
                    Some("当前设备不支持 MetalFX 超分".into()),
                )
            }
        }
        HostUpscaleMethod::XessSr => {
            if report.metalfx_temporal {
                (
                    scale,
                    UpscaleMode::MetalFxTemporal,
                    Some("Metal 后端不支持 XeSS-SR，已回退到 MetalFX 时域超分".into()),
                )
            } else if report.metalfx_spatial {
                (
                    scale,
                    UpscaleMode::MetalFxSpatial,
                    Some("Metal 后端不支持 XeSS-SR，已回退到 MetalFX 空间超分".into()),
                )
            } else {
                (
                    1.0,
                    UpscaleMode::Off,
                    Some("Metal 后端不支持 XeSS-SR 且当前设备不支持 MetalFX".into()),
                )
            }
        }
        HostUpscaleMethod::General | HostUpscaleMethod::Own => {
            if report.metalfx_temporal {
                (scale, UpscaleMode::MetalFxTemporal, None)
            } else if report.metalfx_spatial {
                (scale, UpscaleMode::MetalFxSpatial, None)
            } else {
                (
                    1.0,
                    UpscaleMode::Off,
                    Some("当前设备不支持 MetalFX 超分".into()),
                )
            }
        }
    }
}

/// 将请求与实际生效的 MetalFX 模式映射回桌面端 [`HostUpscaleMethod`]。
pub(super) fn effective_upscale_method(
    requested: Option<HostUpscaleMethod>,
    active: UpscaleMode,
    refused: bool,
) -> Option<HostUpscaleMethod> {
    match active {
        UpscaleMode::Off => None,
        UpscaleMode::MetalFxTemporal => Some(match requested {
            Some(HostUpscaleMethod::Ai) => HostUpscaleMethod::Ai,
            Some(HostUpscaleMethod::XessSr) => HostUpscaleMethod::Own,
            Some(HostUpscaleMethod::General) => HostUpscaleMethod::General,
            Some(HostUpscaleMethod::Own) | None => HostUpscaleMethod::Own,
        }),
        UpscaleMode::MetalFxSpatial => Some(match requested {
            Some(HostUpscaleMethod::Ai) if refused => HostUpscaleMethod::Own,
            Some(HostUpscaleMethod::XessSr) => HostUpscaleMethod::Own,
            _ => HostUpscaleMethod::General,
        }),
    }
}

/// `MetalHost` 侧缓存的超分请求与拒绝/失败状态。
#[cfg(target_os = "macos")]
#[derive(Default)]
pub(super) struct MetalQualityState {
    requested: Option<HostUpscaleMethod>,
    refused: Option<String>,
    failed: Option<String>,
}

#[cfg(target_os = "macos")]
impl MetalQualityState {
    pub(super) fn apply_quality(
        &mut self,
        renderer: &mut mw_metal::Renderer,
        q: HostQuality,
    ) -> HostQualityOutcome {
        let (scale, mode, pre_refused) = resolve_upscale_request(&q, renderer.report());
        self.requested = q.temporal.then_some(q.method);
        renderer.set_upscale(scale, mode);
        let active = renderer.upscale_active_mode();
        self.refused = pre_refused.or_else(|| renderer.upscale_refused().map(str::to_owned));
        let unavailable = (mode != UpscaleMode::Off && active == UpscaleMode::Off)
            || (q.temporal && mode == UpscaleMode::Off);
        self.failed = if unavailable {
            self.refused.clone()
        } else {
            None
        };
        HostQualityOutcome::default()
    }

    pub(super) fn upscale_method(
        &self,
        renderer: &mw_metal::Renderer,
    ) -> Option<HostUpscaleMethod> {
        let active = renderer.upscale_active_mode();
        effective_upscale_method(
            self.requested,
            active,
            self.upscale_refused(renderer).is_some(),
        )
    }

    pub(super) fn upscale_refused<'a>(
        &'a self,
        renderer: &'a mw_metal::Renderer,
    ) -> Option<&'a str> {
        self.refused
            .as_deref()
            .or_else(|| renderer.upscale_refused())
    }

    pub(super) fn upscale_failed(&self) -> Option<&str> {
        self.failed.as_deref()
    }
}

#[cfg(test)]
mod tests;
