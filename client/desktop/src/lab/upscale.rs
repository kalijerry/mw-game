//! 实验页只提供通用超分的固定比例测试，不修改玩家保存的画质参数。
use crate::render_host::HostQuality;
use mw_graphics::{Renderer, UpscaleMethod};
use mw_lab::Session;
use std::sync::atomic::{AtomicBool, Ordering};

pub(super) const ID: &str = "upscale-general";
static ACTIVE: AtomicBool = AtomicBool::new(false);

fn active() -> bool {
    !crate::fast_raster::enabled() && ACTIVE.load(Ordering::Relaxed)
}

pub(super) fn sync(session: &Session) {
    ACTIVE.store(session.active(ID), Ordering::Relaxed);
}

pub fn quality(mut quality: HostQuality) -> HostQuality {
    if active() {
        quality.scale = 0.5;
        quality.temporal = true;
        quality.sharpness = 0.;
        quality.glow = true;
    }
    quality
}

pub fn line(gpu: &Renderer) -> Option<String> {
    if !active() {
        return None;
    }
    let name = match gpu.upscale_method() {
        Some(UpscaleMethod::General) => "通用超分",
        Some(UpscaleMethod::XessSr) => "厂商超分",
        Some(UpscaleMethod::Nss) => "神经采样",
        _ if gpu.render_size().1.is_some() => "通用超分不可用",
        _ => "通用超分准备中",
    };
    let pass = gpu.gpu_passes().iter().find(|p| p.name == "upscale");
    let time = match (pass, gpu.gpu_ms()) {
        (Some(p), Some(total)) => format!("超分这一步 {:.2} 毫秒，整帧 {total:.2} 毫秒", p.ms),
        _ => "显卡耗时未知".to_string(),
    };
    Some(format!("超分：{name} · {time} · F3+Y 退出测试"))
}
