//! 记录真实帧中交出的网格和当前视距内的缺口。

use super::{options::Config, DT, FPS};
use glam::DVec3;
use mw_net_glue::bench::FlightWorld;
use mw_play::bench::{summarize_us, HostInfo};
use mw_player::{cell_at, Carried};
use mw_world::{BlockPos, ChunkPos, CHUNK_SIZE};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::fmt::Write;
use std::path::Path;
use std::time::{Duration, Instant};

pub(super) struct Capture {
    pub(super) started: Instant,
    pub(super) targets: usize,
    pub(super) backlog: usize,
    elapsed: Duration,
    frames_us: Vec<u64>,
    center: Option<ChunkPos>,
    view: HashSet<ChunkPos>,
    seen: HashSet<ChunkPos>,
    pending: HashSet<ChunkPos>,
    ready_on_entry: usize,
    became_ready: usize,
    delivered: HashSet<ChunkPos>,
    backlog_peak: usize,
    waiting_upload_peak: usize,
}

impl Capture {
    pub(super) fn new(started: Instant) -> Self {
        Self {
            started,
            targets: 0,
            backlog: 0,
            elapsed: Duration::ZERO,
            frames_us: Vec::new(),
            center: None,
            view: HashSet::new(),
            seen: HashSet::new(),
            pending: HashSet::new(),
            ready_on_entry: 0,
            became_ready: 0,
            delivered: HashSet::new(),
            backlog_peak: 0,
            waiting_upload_peak: 0,
        }
    }

    pub(super) fn frame(
        &mut self,
        world: &mut FlightWorld,
        pose: Option<Carried>,
    ) -> Result<(), String> {
        let frame = Instant::now();
        let out = world.frame(DT, pose)?;
        self.frames_us.push(micros(frame.elapsed()));
        self.observe(world);
        for mesh in out.meshes {
            let [x, y, z] = mesh.key;
            let pos = ChunkPos::new(x, y, z);
            if self.view.contains(&pos) {
                self.delivered.insert(pos);
            }
        }
        Ok(())
    }

    pub(super) fn observe(&mut self, world: &FlightWorld) {
        let game = world.game();
        if !game.remote_ready() {
            return;
        }
        let cell = cell_at(game.player().camera().eye);
        let center = BlockPos::new(cell.x, cell.y, cell.z).chunk();
        let ready = |pos| game.is_chunk_loaded(pos) && game.is_chunk_meshed(pos);
        if self.center != Some(center) {
            self.center = Some(center);
            self.view = game.target_chunks().into_iter().collect();
            for &pos in &self.view {
                if self.seen.insert(pos) {
                    if ready(pos) {
                        self.ready_on_entry += 1;
                    } else {
                        self.pending.insert(pos);
                    }
                }
            }
        }
        self.targets = self.view.len();
        self.backlog = 0;
        for &pos in &self.view {
            if ready(pos) {
                self.became_ready += usize::from(self.pending.remove(&pos));
            } else {
                self.backlog += 1;
            }
        }
        self.backlog_peak = self.backlog_peak.max(self.backlog);
        self.waiting_upload_peak = self.waiting_upload_peak.max(game.stats().waiting_to_upload);
    }

    pub(super) fn finish(&mut self) {
        self.elapsed = self.started.elapsed();
    }

    fn rate(&self) -> f64 {
        self.delivered.len() as f64 / self.elapsed.as_secs_f64().max(1e-9)
    }
}

pub(super) struct Row {
    pub(super) run: usize,
    pub(super) threads: usize,
    pub(super) active_threads: usize,
    pub(super) phase: &'static str,
    pub(super) capture: Capture,
    pub(super) from: [f64; 3],
    pub(super) to: [f64; 3],
    pub(super) near_ready: Option<Duration>,
}

impl Row {
    fn json(&self) -> Value {
        let c = &self.capture;
        let latency = summarize_us(&c.frames_us);
        json!({
            "run": self.run,
            "phase": self.phase,
            "threads_requested": self.threads,
            "threads_active": self.active_threads,
            "from": self.from,
            "to": self.to,
            "wall_us": micros(c.elapsed),
            "near_ready_us": self.near_ready.map(micros),
            "frames": latency.count,
            "frame_p50_us": latency.p50_us,
            "frame_p95_us": latency.p95_us,
            "frame_p99_us": latency.p99_us,
            "target_chunks_end": c.targets,
            "visible_backlog_peak": c.backlog_peak,
            "visible_backlog_end": c.backlog,
            "waiting_upload_peak": c.waiting_upload_peak,
            "unique_target_chunks": c.seen.len(),
            "ready_on_first_view_frame": c.ready_on_entry,
            "target_chunks_became_ready": c.became_ready,
            "target_chunks_ready_per_wall_sec": c.became_ready as f64 / c.elapsed.as_secs_f64().max(1e-9),
            "wall_speed": DVec3::from_array(self.from).distance(DVec3::from_array(self.to)) / c.elapsed.as_secs_f64().max(1e-9),
            "mesh_chunks_delivered": c.delivered.len(),
            "mesh_chunks_per_wall_sec": c.rate(),
        })
    }

    fn markdown(&self, out: &mut String) {
        let c = &self.capture;
        let latency = summarize_us(&c.frames_us);
        let near = self
            .near_ready
            .map_or_else(|| "—".into(), |t| format!("{:.1}", ms(t)));
        writeln!(
            out,
            "| {} | {}/{} | {} | {:.1} | {} | {:.2}/{:.2} | {}/{} | {} | {} | {} | {:.1} |",
            self.run,
            self.threads,
            self.active_threads,
            self.phase,
            ms(c.elapsed),
            near,
            latency.p95_us as f64 / 1000.0,
            latency.p99_us as f64 / 1000.0,
            c.backlog_peak,
            c.backlog,
            c.waiting_upload_peak,
            c.became_ready,
            c.delivered.len(),
            c.rate(),
        )
        .unwrap();
    }
}

pub(super) fn write(cfg: &Config, rows: &[Row]) -> Result<(), String> {
    let host = HostInfo::collect();
    let data = json!({
        "seed": cfg.bench.seed,
        "radius_h": cfg.bench.radius_h,
        "radius_v": cfg.bench.radius_v,
        "distance": cfg.distance,
        "speed": cfg.speed,
        "height_above_spawn": cfg.height,
        "nominal_fps": FPS,
        "chunk_side": CHUNK_SIZE,
        "host": {
            "os": host.os, "arch": host.arch, "cpu": host.cpu_model,
            "logical_cpus": host.logical_cpus, "memory_kib": host.mem_total_kib,
            "debug_assertions": cfg!(debug_assertions), "features": host.features, "revision": host.git_commit,
        },
        "rows": rows.iter().map(Row::json).collect::<Vec<_>>(),
    });
    let mut md = format!(
        "# 无图形飞行区块基准\n\n种子 {}，视距 {}/{}，每程 {} 格，{} 格/秒，{} Hz，脚底高于出生点 {} 格。\n\n",
        cfg.bench.seed, cfg.bench.radius_h, cfg.bench.radius_v, cfg.distance, cfg.speed, FPS, cfg.height,
    );
    if let Some(route) = rows.iter().find(|row| row.phase == "flight") {
        writeln!(md, "出程脚底坐标：{:?} → {:?}。\n", route.from, route.to).unwrap();
    }
    md.push_str("| 次数 | 请求/实际线程 | 场景 | 墙钟 ms | 近处就绪 ms | 帧 P95/P99 ms | 视距缺块峰值/末值 | 待交出峰值 | 目标补齐数 | 网格区块 | 网格区块/秒 |\n");
    md.push_str("| ---: | ---: | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |\n");
    for row in rows {
        row.markdown(&mut md);
    }
    if let Some(path) = &cfg.bench.out_json {
        save(path, &format!("{data:#}\n"))?;
    }
    if let Some(path) = &cfg.bench.out_md {
        save(path, &md)?;
    }
    print!("{md}");
    Ok(())
}

fn save(path: &Path, contents: &str) -> Result<(), String> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("创建 {} 失败：{e}", parent.display()))?;
    }
    std::fs::write(path, contents).map_err(|e| format!("写入 {} 失败：{e}", path.display()))
}

fn micros(t: Duration) -> u64 {
    t.as_micros() as u64
}

fn ms(t: Duration) -> f64 {
    t.as_secs_f64() * 1000.0
}
