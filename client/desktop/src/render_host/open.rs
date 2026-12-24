//! 桌面端渲染宿主构造入口：按 [`RenderBackend`] 打开 `wgpu` 或原生 `Metal` 后端。

#[cfg(target_os = "macos")]
use super::metal_host::MetalHost;
use super::{RenderHost, WgpuHost};
use crate::metal_backend::RenderBackend;
use std::sync::Arc;
use winit::window::Window;

/// 打开默认的 `wgpu` 渲染宿主并装箱为 [`RenderHost`]。
fn open_wgpu(
    window: Arc<Window>,
    size: [u32; 2],
    compat: bool,
    method: mw_graphics::UpscaleMethod,
) -> Result<Box<dyn RenderHost>, String> {
    let gpu = mw_graphics::Renderer::window(window, size, compat, method)?;
    Ok(Box::new(WgpuHost::new(gpu)))
}

/// 打开原生 `Metal` 渲染宿主（仅 macOS 可用，其余平台返回明确错误）。
pub(crate) fn open_metal(
    window: Arc<Window>,
    size: [u32; 2],
    vsync: bool,
) -> Result<Box<dyn RenderHost>, String> {
    #[cfg(target_os = "macos")]
    {
        let host = MetalHost::window(window, size, vsync)?;
        Ok(Box::new(host))
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (window, size, vsync);
        Err("原生 Metal 后端仅支持 macOS；请使用默认的 wgpu 后端".into())
    }
}

/// 根据目标后端打开桌面渲染宿主。
pub(crate) fn open_backend(
    backend: RenderBackend,
    window: Arc<Window>,
    size: [u32; 2],
    compat: bool,
    method: mw_graphics::UpscaleMethod,
    vsync: bool,
) -> Result<Box<dyn RenderHost>, String> {
    match backend {
        RenderBackend::Wgpu => open_wgpu(window, size, compat, method),
        RenderBackend::Metal => open_metal(window, size, vsync),
    }
}
