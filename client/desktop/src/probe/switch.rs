//! 开发者工具的开关：启动时按命令行和设置定，游戏里改设置随即生效。

use super::{listen, Dev, DEV, ON};
use crate::render_host::RenderHost;
use std::sync::atomic::{AtomicBool, Ordering};

/// 命令行、环境变量或代理模式要求打开时，设置里关掉也不停。
static FORCED: AtomicBool = AtomicBool::new(false);

fn asked(args: &[std::ffi::OsString]) -> bool {
    args.iter().any(|a| a == "--probe") || std::env::var_os("MW_PROBE").is_some()
}

pub fn enabled(args: &[std::ffi::OsString]) -> bool {
    asked(args) || crate::storage::load_settings().0.dev_tools
}

/// 启动时调用一次；未开启时什么也不做，之后各处的接线调用都是空操作。
pub fn init(on: bool) {
    let args: Vec<_> = std::env::args_os().collect();
    FORCED.store(
        asked(&args) || crate::agent::HUB.get().is_some(),
        Ordering::Relaxed,
    );
    if on {
        start();
    }
}

fn start() {
    mw_telemetry::snapshot_text::provide(super::text::write);
    let dev = DEV.get_or_init(Dev::start);
    if let Ok(mut probe) = dev.probe.lock() {
        if probe.is_none() {
            *probe = listen(&dev.hub, &dev.endpoint);
        }
    }
    ON.store(true, Ordering::Relaxed);
    crate::trace::start();
}

/// 跟着设置开关，不用重启。
pub fn set(on: bool, gpu: &dyn RenderHost) {
    let on = on || FORCED.load(Ordering::Relaxed);
    if on == ON.load(Ordering::Relaxed) {
        return;
    }
    if on {
        start();
        super::attach_gpu(gpu);
        return;
    }
    ON.store(false, Ordering::Relaxed);
    super::netsim::disable();
    crate::trace::stop();
    if let Some(dev) = DEV.get() {
        // 放掉就停止监听。
        if let Ok(mut probe) = dev.probe.lock() {
            probe.take();
        }
    }
}

/// 本进程只读接口的地址和令牌，交给调试器直接连这一局。
pub fn endpoint() -> Option<(String, String)> {
    super::get()?.endpoint.lock().ok()?.clone()
}
