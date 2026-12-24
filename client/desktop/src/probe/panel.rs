//! F6 面板要读的数据快照。

use super::get;
use mw_telemetry::{analyze::SpanRow, threads::ThreadCpu, FrameStats, Telemetry};
use std::sync::Mutex;

/// F6 面板要显示的数据快照。
#[derive(Clone)]
pub struct PanelData {
    pub stats: FrameStats,
    /// 最近各帧的帧时间，毫秒，旧到新。
    pub frame_ms: Vec<f32>,
    pub spans: Vec<SpanRow>,
    pub threads: Vec<ThreadCpu>,
    pub gpu_ms: Option<f64>,
    /// 各绘制步骤的显卡耗时，毫秒，按绘制顺序；显卡不支持时为空。
    pub gpu_passes: Vec<(&'static str, f32)>,
    pub hardware: Vec<String>,
}

static PANEL: Mutex<Option<(std::time::Instant, PanelData)>> = Mutex::new(None);

/// 探针没开时返回 `None`。数据每 0.25 秒重算一次，面板每帧调用也很便宜。
pub fn panel() -> Option<PanelData> {
    let d = get()?;
    let mut cache = PANEL.lock().ok()?;
    if let Some((at, data)) = cache.as_ref() {
        if at.elapsed() < std::time::Duration::from_millis(250) {
            return Some(data.clone());
        }
    }
    let frames = d.hub.recent_frames(240);
    let data = PanelData {
        stats: d.hub.stats(240),
        frame_ms: frames.iter().map(|f| f.dt_us as f32 / 1000.).collect(),
        spans: mw_telemetry::analyze::breakdown_rows(&frames),
        threads: d.hub.threads(),
        gpu_ms: d.hub.gauge_value("gpu.frame_ms"),
        gpu_passes: d.passes.lock().map(|p| p.clone()).unwrap_or_default(),
        hardware: hardware_lines(&d.hub),
    };
    *cache = Some((std::time::Instant::now(), data.clone()));
    Some(data)
}

fn hardware_lines(hub: &Telemetry) -> Vec<String> {
    let s = hub.system();
    let cores = s
        .cpu_physical
        .map_or(format!("{} 线程", s.cpu_logical), |p| {
            format!("{p} 核 {} 线程", s.cpu_logical)
        });
    let mhz = s
        .cpu_max_mhz
        .map_or(String::new(), |m| format!(" · {m} MHz"));
    let mem = s
        .mem_total_kb
        .map_or(String::new(), |k| format!(" · 内存 {} MB", k / 1024));
    let mut out = vec![
        format!("CPU {} · {cores}{mhz}{mem}", s.cpu_model),
        format!("系统 {} {} {}", s.os, s.os_version, s.arch),
    ];
    if let Some(g) = &s.gpu {
        out.push(format!(
            "GPU {} · {} · {}",
            g.name, g.backend, g.device_type
        ));
        out.push(format!("驱动 {} {}", g.driver, g.driver_info));
    }
    out
}
