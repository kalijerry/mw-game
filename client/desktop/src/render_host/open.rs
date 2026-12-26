//! 创建窗口时解析渲染偏好。宿主存活期间只报告实际设备，不跟着菜单的下次启动选项变化。

use super::{RenderHost, WgpuHost};
use mw_graphics::{BackendPreference, Renderer, UpscaleMethod};
use mw_ui::settings::{GraphicsBackend, Settings};
use std::sync::Arc;
use winit::window::Window;

pub(crate) fn preference(choice: GraphicsBackend) -> BackendPreference {
    match choice {
        GraphicsBackend::Vulkan => BackendPreference::Vulkan,
        GraphicsBackend::Dx12 => BackendPreference::Dx12,
        GraphicsBackend::Auto | GraphicsBackend::NativeMetal => BackendPreference::Auto,
    }
}

/// 实际后端来自适配器。原生与通用宿主在系统上可能使用同一图形接口。
fn name(host: &dyn RenderHost) -> String {
    match host.gpu_info().backend.as_str() {
        "vulkan" => "Vulkan".into(),
        "dx12" => "DX12".into(),
        "metal" if host.backend_name() == "metal" => "Metal (native)".into(),
        "metal" => "Metal (wgpu)".into(),
        other => other.to_owned(),
    }
}

pub(crate) fn fill_backend(settings: &mut Settings, host: &dyn RenderHost) {
    settings.active_backend = Some(name(host));
    settings.backend_override = host.backend_override();
}

/// 仅在进程启动时选用外置超分。设置文件仍只保存开关、比例等通用参数。
pub(super) fn experiment() -> UpscaleMethod {
    static METHOD: std::sync::OnceLock<UpscaleMethod> = std::sync::OnceLock::new();
    *METHOD.get_or_init(|| match std::env::var("MW_EXPERIMENTAL_SR").as_deref() {
        Ok("xess") => UpscaleMethod::XessSr,
        Ok("nss") => UpscaleMethod::Nss,
        _ => UpscaleMethod::General,
    })
}

fn open_metal(
    window: Arc<Window>,
    size: [u32; 2],
    vsync: bool,
    overridden: bool,
) -> Result<Box<dyn RenderHost>, String> {
    #[cfg(target_os = "macos")]
    {
        let mut host = super::metal_host::MetalHost::window(window, size, vsync)?;
        host.overridden = overridden;
        Ok(Box::new(host))
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (window, size, vsync, overridden);
        Err("原生 Metal 后端仅支持 macOS".into())
    }
}

pub(crate) fn open_backend(
    window: Arc<Window>,
    size: [u32; 2],
    settings: &Settings,
    command: Option<GraphicsBackend>,
    compat: bool,
) -> Result<(Box<dyn RenderHost>, Option<String>), String> {
    let fast = crate::fast_raster::enabled();
    let force_dx = cfg!(windows) && compat;
    let overridden = command.is_some() || force_dx || (fast && cfg!(target_os = "macos"));
    let choice = if force_dx {
        GraphicsBackend::Dx12
    } else if fast && cfg!(target_os = "macos") {
        GraphicsBackend::Auto
    } else {
        command.unwrap_or_else(|| settings.graphics_backend.for_platform())
    };
    if choice == GraphicsBackend::NativeMetal {
        match open_metal(window.clone(), size, settings.vsync, overridden) {
            Ok(host) => return Ok((host, None)),
            Err(why) if overridden => return Err(why),
            Err(why) => eprintln!("原生 Metal 启动失败，尝试默认后端：{why}"),
        }
    }
    let gpu =
        Renderer::window_with_preference(window, size, compat, experiment(), preference(choice))?;
    let host = WgpuHost::new(gpu, overridden);
    let actual = name(&host);
    let fallback = match choice {
        GraphicsBackend::Auto => false,
        GraphicsBackend::Dx12 => actual != "DX12",
        GraphicsBackend::Vulkan => actual != "Vulkan",
        GraphicsBackend::NativeMetal => true,
    };
    let message = format!("图形后端偏好 {choice:?}，实际使用 {actual}");
    crate::diag::log(mw_telemetry::Level::Info, "render_host", &message);
    let notice =
        fallback.then(|| mw_ui::i18n::tr_args("desk.backend.fallback", &[("backend", &actual)]));
    Ok((Box::new(host), notice))
}
