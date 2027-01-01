//! 开发者探针接线：把渲染器的显卡参数和主循环的帧时间交给 `mw-telemetry`。
//!
//! 用 `--probe` 启动（或设环境变量 `MW_PROBE=1`，或设置里的“开发者工具”开着，滚动版和开发版默认开）后，本机回环地址上开放只读探针，
//! 外置工具 `mw-mcp` 据此动态读取帧率、分段耗时、日志和硬件参数。退出时写出报告。

mod alerts;
mod bundle;
mod inspect;
mod netsim;
mod ops_dump;
mod panel;
mod switch;
mod text;
pub(crate) use bundle::{
    extension as bundle_extension, note_players as bundle_players, record_key as bundle_key,
    record_msg_header as bundle_msg, save_bundle, CMD_PREFIX_BUNDLE,
};
pub(crate) use netsim::{
    active_control as netsim_control, draw_badge as draw_netsim_badge,
    extension as netsim_extension, CMD_PREFIX_NETSIM,
};
pub(crate) use ops_dump::save as save_ops;

pub use alerts::alert_line;
pub use inspect::set_inspect;
pub use panel::{panel, PanelData};
pub use switch::{enabled, endpoint, init, set};

use crate::render_host::{HostDrawTimes, RenderHost};
use mw_telemetry::{probe::Probe, Level, Telemetry};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

pub struct Dev {
    pub hub: Telemetry,
    probe: Mutex<Option<Probe>>,
    /// 本进程只读接口的地址和令牌。发现文件会被别的实例覆盖，所以刚开就记下。
    endpoint: Mutex<Option<(String, String)>>,
    /// 最近一帧各绘制步骤的显卡耗时，毫秒。
    passes: Mutex<Vec<(&'static str, f32)>>,
}

static DEV: OnceLock<Dev> = OnceLock::new();

/// 现在是否在收集。关掉后各处的接线调用只剩这一次原子读。
static ON: AtomicBool = AtomicBool::new(false);

fn get() -> Option<&'static Dev> {
    if ON.load(Ordering::Relaxed) {
        DEV.get()
    } else {
        None
    }
}

/// 返回当前启用的遥测中枢句柄（未开启探针时返回 `None`）。
pub fn telemetry_hub() -> Option<Telemetry> {
    get().map(|d| d.hub.clone())
}

/// 每轮完成展示后封存本帧。仅填充快照时不调用，耗时并入下次展示。
pub fn frame() {
    if let Some(d) = get() {
        d.hub.frame(crate::trace::frame() / 1000);
    }
}

/// 窗口创建渲染器后调用，记录显卡参数。
pub fn attach_gpu(gpu: &dyn RenderHost) {
    if let Some(d) = get() {
        d.attach_gpu(gpu);
    }
}

/// 给闭包计时并记入当前帧，没有探针时直接执行。
pub fn timed<T>(name: &'static str, f: impl FnOnce() -> T) -> T {
    match get() {
        Some(d) => {
            let _span = d.hub.span(name);
            let _zone = mw_telemetry::trace::Span::named(name);
            f()
        }
        None => f(),
    }
}

/// 与外部渲染器的异步回执共用帧号和场景代次。
#[cfg(all(windows, target_arch = "x86_64"))]
pub(crate) fn render_samples(samples: &[(&str, u64)]) {
    if let Some(dev) = get() {
        for &(name, value) in samples {
            dev.hub.gauge(name, value as f64);
        }
    }
}

pub fn gauges(
    chunks: usize,
    meshes: usize,
    gpu: &dyn RenderHost,
    net: Option<&mw_net::NetSession>,
) {
    if let Some(d) = get() {
        if let Some(ms) = gpu.gpu_ms() {
            d.hub.gauge("gpu.frame_ms", f64::from(ms));
        }
        // 名字按绘制顺序存一份给面板，数值同时进量表供外置工具读取。
        let passes = gpu.gpu_passes();
        for p in &passes {
            d.hub.gauge(&format!("gpu.{}_ms", p.name), f64::from(p.ms));
        }
        if let Ok(mut last) = d.passes.lock() {
            last.clear();
            last.extend(passes.iter().map(|p| (p.name, p.ms)));
        }
        d.hub.gauge("world.chunks_loaded", chunks as f64);
        d.hub.gauge("world.live_meshes", meshes as f64);
        if let Some(net) = net {
            text::chunk_gauges(&d.hub, &net.chunk_stats());
        }
        netsim::note_session(net);
        let traffic = net.and_then(mw_net::NetSession::traffic);
        if let Some(wgpu) = gpu.as_wgpu() {
            crate::trace::sample(chunks, meshes, wgpu, traffic);
        }
    }
}

/// 每帧调用：换了一局时记下它的操作记录和连的是不是别人的服务器，导出的文本要用。
pub fn session(net: Option<&mw_net::NetSession>, hosting: bool) {
    let Some(d) = get() else {
        text::attach_chunks(None);
        return;
    };
    if text::attach_ops(net.map(|n| n.ops())) {
        // 单机的世界也走本机服务端，只有没有自己的宿主才算联机。
        let remote = net.is_some() && !hosting;
        d.hub
            .set_extra("mode", if remote { "remote" } else { "local" });
    }
    text::attach_chunks(net.map(mw_net::NetSession::chunk_diag));
}

/// 渲染器 `draw` 各阶段的耗时，帧时间里没有被分段计到的部分多半在这里。
pub fn draw_times(t: HostDrawTimes) {
    if let Some(d) = get() {
        for (name, ms) in [
            ("draw.slot_wait", t.slot_wait),
            ("draw.turn_wait", t.turn_wait),
            ("draw.acquire", t.acquire),
            ("draw.scene", t.scene),
            ("draw.hud", t.hud),
            ("draw.submit", t.submit),
            ("draw.present", t.present),
            ("draw.scene.cull", t.detail.cull),
            ("draw.scene.sort", t.detail.sort),
            ("draw.scene.batch", t.detail.batch),
            ("draw.scene.write", t.detail.write),
            ("draw.hud.mesh", t.detail.hud_mesh),
            ("draw.hud.upload", t.detail.hud_upload),
            ("draw.hud.record", t.detail.hud_record),
        ] {
            d.hub.add_span(name, (ms * 1000.) as u64);
        }
    }
}

/// 只在探针开启时读累计值。流送的五个子阶段包含在整段更新里，不能重复计入总耗时。
pub(crate) fn stream_start(game: &mw_play::VoxelGame) -> Option<mw_stream::StreamTimings> {
    get().map(|_| game.stream_timings())
}

pub(crate) fn stream_end(game: &mw_play::VoxelGame, before: Option<mw_stream::StreamTimings>) {
    let Some(t) = before else { return };
    let Some(d) = get() else { return };
    let s = game.stream_timings();
    for (name, end, start) in [
        ("update.streamer.plan", s.plan, t.plan),
        ("update.streamer.collect", s.collect, t.collect),
        ("update.streamer.insert", s.insert, t.insert),
        ("update.streamer.light", s.light, t.light),
        ("update.streamer.meshes", s.meshes, t.meshes),
    ] {
        d.hub
            .add_span(name, end.saturating_sub(start).as_micros() as u64);
    }
}

/// 游戏一步里各部分的耗时（`update.<部分>`），加上 `update.extras`：
/// 一帧 `update` 总耗时里不在这些部分里的，如打开界面、手持物品的使用。
pub fn step_times(parts: &[(&'static str, std::time::Duration)], total: std::time::Duration) {
    let Some(d) = get() else { return };
    const NAMES: [(&str, &str); 25] = [
        ("frozen", "update.frozen"),
        ("vehicles", "update.vehicles"),
        ("structures", "update.structures"),
        ("rigs", "update.rigs"),
        ("actors", "update.actors"),
        ("input", "update.input"),
        ("hunger", "update.hunger"),
        ("player", "update.player"),
        ("life", "update.life"),
        ("edit", "update.edit"),
        ("streamer", "update.streamer"),
        ("conduits", "update.conduits"),
        ("events", "update.events.pipes"),
        ("events.thermal", "update.events.thermal"),
        ("fall", "update.fall"),
        ("industry", "update.industry"),
        ("industry.orders", "update.industry.orders"),
        ("industry.solve", "update.industry.solve"),
        ("industry.event_limits", "update.industry.event_limits"),
        ("industry.clients", "update.industry.clients"),
        ("industry.advance", "update.industry.advance"),
        ("events.machines", "update.events.machines"),
        ("disks", "update.disks"),
        ("loose", "update.loose"),
        ("save", "update.save"),
    ];
    let mut sum = std::time::Duration::ZERO;
    let mut events = std::time::Duration::ZERO;
    for (name, time) in parts {
        if matches!(*name, "events" | "events.thermal") {
            events += *time;
        }
        if !name.starts_with("industry.") {
            sum += *time;
        }
        if let Some((_, span)) = NAMES.iter().find(|(n, _)| n == name) {
            d.hub.add_span(span, time.as_micros() as u64);
        }
    }
    d.hub.add_span("update.events", events.as_micros() as u64);
    d.hub.add_span(
        "update.extras",
        total.saturating_sub(sum).as_micros() as u64,
    );
}

/// 退出时写出完整报告并关闭探针，返回报告路径。
pub fn finish() -> Option<PathBuf> {
    let d = get()?;
    d.probe.lock().ok()?.take()?;
    let path = mw_telemetry::probe::default_dir().join("last-report.json");
    mw_telemetry::probe::write_report(&d.hub, &path)
        .ok()
        .map(|_| path)
}

/// 在本机回环地址上开只读接口。
fn listen(hub: &Telemetry, endpoint: &Mutex<Option<(String, String)>>) -> Option<Probe> {
    let port = std::env::var("MW_PROBE_PORT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let probe =
        crate::probe_ext::start_probe(hub.clone(), port, &mw_telemetry::probe::default_dir())
            .map_err(|e| eprintln!("探针启动失败：{e}"))
            .ok()?;
    hub.log(Level::Info, "probe", &format!("探针监听 {}", probe.addr));
    if let (Ok(found), Ok(mut slot)) = (
        mw_telemetry::client::discover_at(&mw_telemetry::probe::default_dir()),
        endpoint.lock(),
    ) {
        *slot = Some((found.addr, found.token));
    }
    Some(probe)
}

impl Dev {
    fn start() -> Self {
        let hub = Telemetry::new(4096, 2000);
        crate::diag::attach_hub(hub.clone());
        hub.set_extra("version", &crate::build_tag());
        hub.set_extra(
            "profile",
            if cfg!(debug_assertions) {
                "debug"
            } else {
                "release"
            },
        );
        let endpoint = Mutex::default();
        let probe = listen(&hub, &endpoint);
        Self {
            hub,
            probe: Mutex::new(probe),
            endpoint,
            passes: Mutex::default(),
        }
    }

    fn attach_gpu(&self, gpu: &dyn RenderHost) {
        self.hub.set_gpu(gpu.gpu_info());
    }
}
