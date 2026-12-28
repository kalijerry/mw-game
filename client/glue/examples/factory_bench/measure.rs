//! 走拍并量数：服务端每拍、画面这边每帧、流量、存读档。
use super::alloc::heap;
use super::build::build;
use super::layout::{plan, Probes};
use mw_items::{ItemRegistry, PlayerInv};
use mw_machine::{Diagnosis, MachineView};
use mw_net_glue::Headless;
use mw_play::VoxelGame;
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use serde_json::{json, Value};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

const BEAT: Duration = Duration::from_millis(50);
/// 工厂相对出生点的西北下角：高出地面，离玩家够近，改动会下发给他。
const LIFT: [i32; 3] = [-24, 40, -24];

pub struct Options {
    pub machines: usize,
    pub seed: i64,
    pub warmup: usize,
    pub ticks: usize,
}

struct Game {
    net: Headless,
    game: VoxelGame,
    items: Arc<ItemRegistry>,
    inv: PlayerInv,
}

impl Game {
    fn open(dir: &Path) -> Result<Self, String> {
        let view = StreamConfig {
            radius_h: 6,
            radius_v: 4,
            ..StreamConfig::default()
        };
        let (net, game) = Headless::open(dir, view, true)?;
        let items = game.shared_catalog().0;
        let mut inv = PlayerInv::new();
        inv.sync(&items);
        let mut this = Self {
            net,
            game,
            items,
            inv,
        };
        let deadline = Instant::now() + Duration::from_secs(600);
        while !this.game.remote_ready() {
            if let Some(why) = &this.net.lost {
                return Err(format!("连接断开：{why}"));
            }
            if Instant::now() > deadline {
                return Err("进世界超时".into());
            }
            this.frame(0.);
            this.net.tick()?;
            std::thread::sleep(Duration::from_millis(2));
        }
        Ok(this)
    }

    fn frame(&mut self, dt: f32) {
        self.net.receive(&mut self.game, &self.items, &mut self.inv);
        self.game.frame(&FrameInput::default(), dt);
        self.net.send_frame(&mut self.game, dt, false);
    }

    /// 按实际节奏走一拍，返回服务端和画面各自耗时（毫秒）。
    fn beat(&mut self) -> Result<(f64, f64), String> {
        let start = Instant::now();
        self.net.tick()?;
        let sim = start.elapsed();
        self.frame(BEAT.as_secs_f32());
        let frame = start.elapsed() - sim;
        std::thread::sleep(BEAT.saturating_sub(start.elapsed()));
        Ok((sim.as_secs_f64() * 1e3, frame.as_secs_f64() * 1e3))
    }

    /// 再跑一会儿让区块重新变脏，做一次自动存档。返回（发起时模拟线程被占住多久，到写完一共多久）。
    fn autosave(&mut self, dir: &Path) -> Result<(f64, f64), String> {
        for _ in 0..100 {
            self.beat()?;
        }
        let start = Instant::now();
        let done = self.net.save_behind(dir)?.ok_or("这一拍不能自动存档")?;
        let stall = start.elapsed().as_secs_f64() * 1e3;
        loop {
            self.beat()?;
            if let Some(result) = done() {
                result?;
                return Ok((stall, start.elapsed().as_secs_f64() * 1e3));
            }
        }
    }

    fn traffic(&self) -> (u64, u64) {
        let taken = self.net.traffic().map(|t| t.take()).unwrap_or_default();
        taken
            .values()
            .fold((0, 0), |(s, r), t| (s + t.sent, r + t.received))
    }
}

fn dist(mut v: Vec<f64>) -> Value {
    v.sort_by(f64::total_cmp);
    let at = |p: usize| v[(v.len() * p).div_ceil(100).saturating_sub(1)];
    let mean = v.iter().sum::<f64>() / v.len() as f64;
    json!({"mean": mean, "p50": at(50), "p99": at(99), "max": at(100)})
}

fn dir_bytes(dir: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    let size = |e: std::fs::DirEntry| match e.metadata() {
        Ok(m) if m.is_dir() => dir_bytes(&e.path()),
        Ok(m) => m.len(),
        Err(_) => 0,
    };
    entries.flatten().map(size).sum()
}

fn rss_bytes() -> Option<u64> {
    let text = std::fs::read_to_string("/proc/self/status").ok()?;
    let line = text.lines().find(|l| l.starts_with("VmRSS:"))?;
    let kb: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    Some(kb * 1024)
}

/// 各类设备确实干了活的个数；有一类全没动就报错。
fn working(net: &Headless, probes: Probes) -> Result<Value, String> {
    let (machines, lines, belts, tanks, vaults) = net.stage(move |s| {
        let factory = s.factory().expect("工厂状态");
        let worked = probes
            .machines
            .iter()
            .filter(|p| {
                let at = mw_world::BlockPos::new(p[0], p[1], p[2]);
                let used = factory
                    .industry
                    .read_machine(at, |machine| machine.energy_used());
                // 整页稳定生产时进度攒着不逐台记，看停工诊断补上。
                used.is_some_and(|e| e > 0)
                    || factory.industry.shop.diagnose(at) == Some(Diagnosis::Running)
            })
            .count();
        let mut moved = |cells: &[_]| {
            cells
                .iter()
                .filter(|&&p| s.total(p).is_ok_and(|n| n > 0))
                .count()
        };
        let lines = moved(&probes.line_out);
        let belts = moved(&probes.belt_out);
        let vaults = moved(&probes.vault_out);
        let tanks = probes
            .tanks
            .iter()
            .filter(|&&p| s.tank(p, "water").is_ok_and(|ml| ml > 0))
            .count();
        (
            [worked, probes.machines.len()],
            [lines, probes.line_out.len()],
            [belts, probes.belt_out.len()],
            [tanks, probes.tanks.len()],
            [vaults, probes.vault_out.len()],
        )
    })?;
    let out = json!({
        "machines_worked": machines[0], "machines": machines[1],
        "pipe_lines": lines, "belts": belts, "fluid_lines": tanks, "vaults": vaults,
    });
    let idle = [lines, belts, tanks, vaults]
        .iter()
        .any(|[a, b]| *b > 0 && *a == 0);
    if idle || machines[0] * 2 < machines[1] {
        return Err(format!("工厂没有正常运转：{out}"));
    }
    Ok(out)
}

fn floor_of(dir: &Path) -> Result<[i32; 3], String> {
    let meta = mw_save::read_world_meta(dir).map_err(|e| e.to_string())?;
    let spawn = meta.spawn.ok_or("世界没有出生点")?;
    Ok([0, 1, 2].map(|i| spawn[i] as i32 + LIFT[i]))
}

/// 在 `dir`（空目录）里建世界、摆好工厂并存盘。同一份存档拿去反复量。
pub fn generate(dir: &Path, opt: &Options) -> Result<Value, String> {
    mw_network::authority::create_world(dir, opt.seed).map_err(|e| format!("{e:#}"))?;
    let origin = floor_of(dir)?;
    let layout = plan(opt.machines);
    let size = [layout.row_len, layout.floors, layout.depth];
    let g = Game::open(dir)?;
    let started = Instant::now();
    g.net
        .stage(move |s| build(s, &layout, origin).map_err(|e| format!("{e:#}")))??;
    g.net.save(dir)?;
    // 测帧机位朝北看，站在工厂里靠南一点的上空。
    let camera = [
        origin[0] + size[0] / 2,
        origin[1] + 25,
        origin[2] + size[2].min(120),
    ];
    Ok(json!({
        "machines": opt.machines, "seed": opt.seed, "origin": origin, "size": size,
        "camera": camera, "build_s": started.elapsed().as_secs_f64(),
    }))
}

/// 打开 [`generate`] 的存档量一遍。会改写存档，调用方传副本。
pub fn run(dir: &Path, opt: &Options) -> Result<Value, String> {
    let origin = floor_of(dir)?;
    let probes = plan(opt.machines).probes(origin);
    let start = Instant::now();
    let mut g = Game::open(dir)?;
    g.net.tick()?;
    let load_ms = start.elapsed().as_secs_f64() * 1e3;
    for _ in 0..opt.warmup {
        g.beat()?;
    }
    g.traffic();
    let (mut sim, mut frame) = (Vec::new(), Vec::new());
    let window = Instant::now();
    for _ in 0..opt.ticks {
        let (s, f) = g.beat()?;
        sim.push(s);
        frame.push(f);
    }
    let seconds = window.elapsed().as_secs_f64();
    let (sent, received) = g.traffic();
    let (live, peak) = heap();
    let rss = rss_bytes();
    let working = working(&g.net, probes)?;

    let start = Instant::now();
    g.net.save(dir)?;
    let save_ms = start.elapsed().as_secs_f64() * 1e3;

    let (autosave_stall_ms, autosave_ms) = g.autosave(dir)?;

    Ok(json!({
        "autosave_stall_ms": autosave_stall_ms, "autosave_ms": autosave_ms,
        "machines": opt.machines, "ticks": opt.ticks, "working": working,
        "sim_ms": dist(sim), "client_ms": dist(frame),
        "heap_bytes": live, "heap_peak_bytes": peak, "rss_bytes": rss,
        "save_ms": save_ms, "load_ms": load_ms, "save_bytes": dir_bytes(dir),
        "net_up_bps": sent as f64 / seconds, "net_down_bps": received as f64 / seconds,
    }))
}
