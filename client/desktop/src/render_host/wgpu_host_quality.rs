//! `wgpu` 后端的画质、超分与插帧装配辅助（从 `wgpu_host.rs` 拆分以维持单文件行数上限）。

use super::{HostQuality, HostQualityOutcome};
use mw_graphics::{
    framegen::{Extrapolator, FrameGenerator, MetalFxInterpolator},
    DepthBlur, Quality, Renderer, UpscaleMethod,
};

/// 将桌面端 [`HostQuality`] 转交给渲染器。旧的内置算法统一使用通用超分。
pub(super) fn apply_quality(
    gpu: &mut Renderer,
    q: HostQuality,
    method: UpscaleMethod,
) -> HostQualityOutcome {
    let glow_error = gpu.set_glow(q.glow).err();
    gpu.set_depth_blur(if q.depth_blur {
        DepthBlur::Background
    } else {
        DepthBlur::Off
    });
    if let Some((voxels, _)) = gpu.voxels() {
        voxels.set_improved_fog(q.improved_fog);
    }
    let occlusion_error = set_occlusion(gpu, q.occlusion).err();
    gpu.set_quality(Quality {
        scale: q.scale,
        temporal: q.temporal,
        sharpness: q.sharpness,
        method,
    });
    HostQualityOutcome {
        glow_error,
        occlusion_error,
    }
}

/// 装上或撤掉遮挡剔除；状态没变时什么也不做，免得重编管线。
pub(crate) fn set_occlusion(gpu: &mut Renderer, on: bool) -> Result<(), String> {
    if on == gpu.has_chunk_culler() {
        return Ok(());
    }
    if on {
        gpu.set_chunk_culler(|device| Box::new(mw_occlusion::Occlusion::new(device)))
    } else {
        gpu.remove_chunk_culler();
        Ok(())
    }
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
