//! 创建窗口时解析渲染偏好。宿主存活期间只报告实际设备，不跟着菜单的下次启动选项变化。

use super::{HostUpscaleMethod, RenderHost, WgpuHost};
use mw_graphics::{BackendPreference, Renderer, UpscaleMethod, WindowRenderer};
use mw_ui::settings::{GraphicsBackend, Settings, StartupDevice, UpscaleMethod as Choice};
use std::sync::{Arc, Mutex, PoisonError};
use winit::window::Window;

pub(crate) fn preference(choice: GraphicsBackend) -> BackendPreference {
    match choice {
        GraphicsBackend::Vulkan => BackendPreference::Vulkan,
        GraphicsBackend::Dx12 => BackendPreference::Dx12,
        GraphicsBackend::Auto | GraphicsBackend::NativePipeline | GraphicsBackend::NativeMetal => {
            BackendPreference::Auto
        }
    }
}

/// 实际后端来自适配器。原生与通用宿主在系统上可能使用同一图形接口。
fn name(host: &dyn RenderHost) -> String {
    match host.gpu_info().backend.as_str() {
        "native-vulkan" => "Vulkan (native)".into(),
        "vulkan" => "Vulkan".into(),
        "dx12" => "DX12".into(),
        "metal" if host.backend_name() == "metal" => "Metal (native)".into(),
        "metal" => "Metal (wgpu)".into(),
        other => other.to_owned(),
    }
}

/// 最近一次创建窗口时的设备选择，设置页据此判断要不要重启。
static STARTUP: Mutex<Option<StartupDevice>> = Mutex::new(None);

pub(crate) fn fill_backend(settings: &mut Settings, host: &dyn RenderHost) {
    settings.active_backend = Some(name(host));
    settings.backend_override = host.backend_override();
    settings.startup = *STARTUP.lock().unwrap_or_else(PoisonError::into_inner);
    settings.upscale.startup_method = Some(host.startup_upscale().choice());
    settings.upscale.active_method = host.upscale_method().map(HostUpscaleMethod::choice);
}

impl HostUpscaleMethod {
    /// UI 分别报告创建设备时请求的算法和当前真正出图的算法。
    pub(crate) fn choice(self) -> Choice {
        match self {
            Self::XessSr => Choice::XessSr,
            Self::Nss => Choice::NssMid,
            Self::General | Self::Own | Self::Ai => Choice::General,
        }
    }
}

/// 设备特性在创建窗口时确定。诊断启动参数只覆盖本次运行，不写入设置。
fn startup_upscale(saved: Choice, experiment: Option<&str>) -> UpscaleMethod {
    match experiment {
        Some("xess") => UpscaleMethod::XessSr,
        Some("nss") => UpscaleMethod::Nss,
        Some("general") => UpscaleMethod::General,
        _ => match saved.for_platform() {
            Choice::XessSr => UpscaleMethod::XessSr,
            Choice::NssMid => UpscaleMethod::Nss,
            _ => UpscaleMethod::General,
        },
    }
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
    *STARTUP.lock().unwrap_or_else(PoisonError::into_inner) = Some(StartupDevice {
        backend: settings.graphics_backend.for_platform(),
        lamp_ray_query: settings.lamp_ray_query,
    });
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
    #[cfg(all(windows, target_arch = "x86_64"))]
    if choice == GraphicsBackend::NativePipeline {
        match super::native::Native::new(Some(window.clone()), size, settings.vsync, overridden) {
            Ok(host) => return Ok((Box::new(host), None)),
            Err(why) => {
                let message = format!("本机管线未启用，回退默认后端，{why}");
                crate::diag::log(mw_telemetry::Level::Warn, "render_host", &message);
                eprintln!("{message}");
            }
        }
    }
    if choice == GraphicsBackend::NativeMetal {
        match open_metal(window.clone(), size, settings.vsync, overridden) {
            Ok(host) => return Ok((host, None)),
            Err(why) if overridden => return Err(why),
            Err(why) => eprintln!("原生 Metal 启动失败，尝试默认后端：{why}"),
        }
    }
    let experiment = std::env::var("MW_EXPERIMENTAL_SR").ok();
    let method = startup_upscale(settings.upscale.method, experiment.as_deref());
    let wake_window = Arc::downgrade(&window);
    mw_graphics::set_lamp_ray_query(settings.lamp_ray_query);
    let mut gpu =
        Renderer::window_with_preference(window, size, compat, method, preference(choice))?;
    crate::air::apply(&mut gpu);
    let mut gpu = WindowRenderer::new(gpu);
    gpu.set_waker(move || {
        if let Some(window) = wake_window.upgrade() {
            window.request_redraw();
        }
    });
    let host = WgpuHost::new(gpu, overridden, method);
    let actual = name(&host);
    let fallback = match choice {
        GraphicsBackend::Auto => false,
        GraphicsBackend::Dx12 => actual != "DX12",
        GraphicsBackend::Vulkan => actual != "Vulkan",
        GraphicsBackend::NativeMetal | GraphicsBackend::NativePipeline => true,
    };
    let message = format!("图形后端偏好 {choice:?}，实际使用 {actual}");
    crate::diag::log(mw_telemetry::Level::Info, "render_host", &message);
    let notice =
        fallback.then(|| mw_ui::i18n::tr_args("desk.backend.fallback", &[("backend", &actual)]));
    Ok((Box::new(host), notice))
}
