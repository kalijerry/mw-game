//! 开发者探针接线：把渲染器的显卡参数和主循环的帧时间交给 `mw-telemetry`。
//!
//! 用 `--probe` 启动（或设环境变量 `MW_PROBE=1`，或在设置里打开“开发者探针”）后，本机回环地址上开放只读探针，
//! 外置工具 `mw-mcp` 据此动态读取帧率、分段耗时、日志和硬件参数。退出时写出报告。

use mw_graphics::Renderer;
use mw_telemetry::{probe::Probe, GpuInfo, Level, Telemetry};
use std::path::PathBuf;

pub struct Dev {
    pub hub: Telemetry,
    probe: Option<Probe>,
}

pub fn enabled(args: &[std::ffi::OsString]) -> bool {
    args.iter().any(|a| a == "--probe")
        || std::env::var_os("MW_PROBE").is_some()
        || crate::storage::load_settings().0.dev_probe
}

impl Dev {
    pub fn start() -> Self {
        let hub = Telemetry::new(4096, 2000);
        hub.set_extra("version", &crate::build_tag());
        hub.set_extra("profile", if cfg!(debug_assertions) { "debug" } else { "release" });
        let port = std::env::var("MW_PROBE_PORT").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
        let probe = Probe::start(hub.clone(), port, &mw_telemetry::probe::default_dir())
            .map_err(|e| eprintln!("探针启动失败：{e}"))
            .ok();
        if let Some(p) = &probe {
            hub.log(Level::Info, "probe", &format!("探针监听 {}", p.addr));
        }
        Self { hub, probe }
    }

    pub fn attach_gpu(&self, gpu: &Renderer) {
        let r = gpu.gpu_report();
        self.hub.set_gpu(GpuInfo {
            name: r.name.clone(),
            vendor_id: r.vendor_id,
            device_id: r.device_id,
            device_type: r.device_type.clone(),
            backend: r.backend.clone(),
            driver: r.driver.clone(),
            driver_info: r.driver_info.clone(),
            limits: r.details.clone(),
        });
    }

    /// 退出时写出完整报告，返回路径。
    pub fn finish(&self) -> Option<PathBuf> {
        self.probe.as_ref()?;
        let path = mw_telemetry::probe::default_dir().join("last-report.json");
        mw_telemetry::probe::write_report(&self.hub, &path).ok().map(|_| path)
    }
}

/// 有探针时给闭包计时并记入当前帧，没有时直接执行。
pub fn timed<T>(dev: &Option<Dev>, name: &'static str, f: impl FnOnce() -> T) -> T {
    match dev {
        Some(d) => {
            let _span = d.hub.span(name);
            f()
        }
        None => f(),
    }
}

impl Dev {
    pub fn gauges(&self, chunks: usize, meshes: usize, gpu_ms: Option<f32>) {
        if let Some(ms) = gpu_ms {
            self.hub.gauge("gpu.frame_ms", f64::from(ms));
        }
        self.hub.gauge("world.chunks_loaded", chunks as f64);
        self.hub.gauge("world.live_meshes", meshes as f64);
    }
}
