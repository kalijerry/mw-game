//! `wgpu` 后端的画质、超分与插帧装配辅助（从 `wgpu_host.rs` 拆分以维持单文件行数上限）。

use super::{HostQuality, HostQualityOutcome, HostUpscaleMethod};
use mw_graphics::{
    framegen::{Extrapolator, FrameGenerator, MetalFxInterpolator},
    DepthBlur, Quality, Renderer, UpscaleMethod,
};

fn to_wgpu_upscale(method: HostUpscaleMethod) -> UpscaleMethod {
    match method {
        HostUpscaleMethod::Ai => UpscaleMethod::Ai,
        HostUpscaleMethod::General => UpscaleMethod::General,
        HostUpscaleMethod::Own => UpscaleMethod::Own,
        HostUpscaleMethod::XessSr => UpscaleMethod::XessSr,
    }
}

/// 将桌面端 [`HostQuality`] 原样转发给 `mw_graphics::Renderer`（零行为变更）。
pub(super) fn apply_quality(gpu: &mut Renderer, q: HostQuality) -> HostQualityOutcome {
    let glow_error = gpu.set_glow(q.glow).err();
    gpu.set_depth_blur(if q.depth_blur {
        DepthBlur::Background
    } else {
        DepthBlur::Off
    });
    gpu.set_quality(Quality {
        scale: q.scale,
        temporal: q.temporal,
        sharpness: q.sharpness,
        method: to_wgpu_upscale(q.method),
    });
    HostQualityOutcome { glow_error }
}

/// 按既有策略在 `wgpu` 上装配插帧生成器（优先可选 MetalFX，失败回退到外推）。
pub(super) fn install_frame_generator(
    gpu: &mut Renderer,
    prefer_native: bool,
) -> Result<(), String> {
    if gpu.generating() {
        return Ok(());
    }
    gpu.set_frame_generator(|device| -> Box<dyn FrameGenerator> {
        if prefer_native {
            match MetalFxInterpolator::new(device) {
                Ok(gen) => return Box::new(gen),
                Err(why) => {
                    let msg = format!("MetalFX 插帧回退到外推：{why}");
                    crate::diag::log(mw_telemetry::Level::Error, "voxel_app", &msg);
                    eprintln!("{msg}");
                }
            }
        }
        // 仅显式选择时开启多帧外推；原生插值仍使用自身的时序。
        let factor = match std::env::var("MW_FRAMEGEN_FACTOR").as_deref() {
            Ok("3") => 3,
            Ok("4") => 4,
            _ => 2,
        };
        Box::new(Extrapolator::with_factor(device, factor))
    })
}
