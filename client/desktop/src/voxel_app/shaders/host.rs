//! 渲染宿主无关的档位与超分枚举转换辅助（从 `shaders.rs` 拆分）。

use super::{report, steps, tier};
use crate::render_host::{HostQuality, HostShaderTier, RenderHost};
use mw_graphics::voxel::pack::Tier;
use mw_ui::settings::ShaderTier;

/// 仅传给渲染宿主，保留设置页和存盘中的画质选项。
pub(super) const FAST_RASTER: HostQuality = HostQuality {
    scale: 1.,
    temporal: false,
    sharpness: 0.,
    glow: false,
    depth_blur: false,
    improved_fog: false,
    occlusion: false,
};

pub(super) fn to_host_tier(tier: Tier) -> HostShaderTier {
    match tier {
        Tier::Baseline => HostShaderTier::Baseline,
        Tier::Low => HostShaderTier::Low,
        Tier::Medium => HostShaderTier::Medium,
        Tier::High => HostShaderTier::High,
        Tier::Top => HostShaderTier::Top,
        Tier::Cinema => HostShaderTier::Cinema,
    }
}

pub(super) fn from_host_tier(tier: HostShaderTier) -> Tier {
    match tier {
        HostShaderTier::Baseline => Tier::Baseline,
        HostShaderTier::Low => Tier::Low,
        HostShaderTier::Medium => Tier::Medium,
        HostShaderTier::High => Tier::High,
        HostShaderTier::Top => Tier::Top,
        HostShaderTier::Cinema => Tier::Cinema,
    }
}

/// 在通用渲染宿主上按 `want` 逐档尝试切换着色器档位。
pub(super) fn settle_host(gpu: &mut dyn RenderHost, want: ShaderTier) -> ShaderTier {
    for step in steps(want) {
        match gpu.set_shader_tier(to_host_tier(tier(step))) {
            Ok(()) => return step,
            Err(e) => report(&e),
        }
    }
    ShaderTier::Basic
}
