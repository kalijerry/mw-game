//! 固定轨迹的无图形区块加载基准。

mod options;
mod record;

use glam::{DVec3, Vec3};
use mw_net_glue::bench::{FlightWorld, Hosted};
use mw_play::bench::{cache::TempDir, stream_config, BenchHost};
use mw_play::Mode;
use mw_player::{Carried, Look};
use options::Config;
use record::{Capture, Row};
use std::time::{Duration, Instant};

const FPS: f64 = 60.0;
const DT: f32 = 1.0 / FPS as f32;

pub(crate) fn run(args: &[String]) -> Result<(), String> {
    if args == ["--help"] {
        println!("{}", options::HELP);
        return Ok(());
    }
    let cfg = Config::parse(args)?;
    let mut rows = Vec::new();
    for &threads in &cfg.bench.threads {
        for run in 1..=cfg.bench.runs {
            eprintln!("飞行基准：线程 {threads}，第 {run}/{} 次", cfg.bench.runs);
            let mut sample = run_once(&cfg, threads, run)
                .map_err(|e| format!("线程 {threads}，第 {run} 次：{e}"))?;
            rows.append(&mut sample);
        }
    }
    record::write(&cfg, &rows)
}

fn run_once(cfg: &Config, threads: usize, run: usize) -> Result<Vec<Row>, String> {
    let dir = TempDir::create("mw-bench-flight")?;
    let view = stream_config(&cfg.bench, threads);
    let begin = Instant::now();
    Hosted.create(dir.path(), cfg.bench.seed)?;
    let mut world = FlightWorld::open(dir.path(), view)?;
    let mut cold = Capture::new(begin);
    let cold_ready = settle(&mut world, &mut cold, None, cfg.timeout(), "冷启动")?;
    let active_threads = world.game().thread_budget().chunks;
    let spawn = world.game().spawn();
    let start = spawn + DVec3::Y * cfg.height;
    let end = start + DVec3::X * cfg.distance;

    world.spectate();
    let mode_started = Instant::now();
    while world.game().remote_mode() != Some(Mode::Spectator) {
        if mode_started.elapsed() >= cfg.timeout() {
            return Err("等待旁观模式超时".into());
        }
        let frame = Instant::now();
        world.frame(DT, None)?;
        pace(frame.elapsed(), Duration::from_secs_f64(1.0 / FPS));
    }
    let mut prepare = Capture::new(Instant::now());
    settle(
        &mut world,
        &mut prepare,
        Some(pose(start, 1.0, 0.0)),
        cfg.timeout(),
        "准备起飞",
    )?;

    let (outbound, finish) = fly(cfg, &mut world, start, end, 1.0)?;
    let (returning, revisit) = fly(cfg, &mut world, end, start, -1.0)?;
    Ok([
        ("cold_start", cold, spawn, spawn, cold_ready),
        ("flight", outbound, start, end, None),
        ("flight_settle", finish, end, end, None),
        ("warm_revisit", returning, end, start, None),
        ("revisit_settle", revisit, start, start, None),
    ]
    .into_iter()
    .map(|(phase, capture, from, to, near_ready)| Row {
        run,
        threads,
        active_threads,
        phase,
        capture,
        from: from.to_array(),
        to: to.to_array(),
        near_ready,
    })
    .collect())
}

fn fly(
    cfg: &Config,
    world: &mut FlightWorld,
    from: DVec3,
    to: DVec3,
    direction: f32,
) -> Result<(Capture, Capture), String> {
    let mut movement = Capture::new(Instant::now());
    // 第一步可能跨过区块边界，先纳入起点视距，不增加帧样本。
    movement.observe(world);
    let sim_secs = cfg.distance / cfg.speed;
    let frames = (sim_secs * FPS).ceil() as u64;
    for frame in 1..=frames {
        // 按整段的绝对时点推进，避免每次休眠的误差累积。慢帧也不跳过采样点。
        let time = (frame as f64 / FPS).min(sim_secs);
        pace(movement.started.elapsed(), Duration::from_secs_f64(time));
        let progress = time / sim_secs;
        movement.frame(
            world,
            Some(pose(from.lerp(to, progress), direction, cfg.speed as f32)),
        )?;
    }
    movement.finish();

    let mut settling = Capture::new(Instant::now());
    settle(
        world,
        &mut settling,
        Some(pose(to, direction, 0.0)),
        cfg.timeout(),
        if direction > 0.0 {
            "出程补齐"
        } else {
            "回访补齐"
        },
    )?;
    Ok((movement, settling))
}

fn pose(at: DVec3, direction: f32, speed: f32) -> Carried {
    Carried {
        pos: at,
        previous: at,
        vel: Vec3::X * (direction * speed),
        look: Look {
            yaw: direction * std::f32::consts::FRAC_PI_2,
            pitch: 0.0,
        },
    }
}

fn settle(
    world: &mut FlightWorld,
    capture: &mut Capture,
    at: Option<Carried>,
    timeout: Duration,
    label: &str,
) -> Result<Option<Duration>, String> {
    let mut near_ready = None;
    loop {
        if capture.started.elapsed() >= timeout {
            return Err(format!(
                "{label}超时（{} 秒），视距内待就绪区块 {}/{}",
                timeout.as_secs(),
                capture.backlog,
                capture.targets
            ));
        }
        let frame = Instant::now();
        capture.frame(world, at)?;
        if world.game().remote_ready() {
            if at.is_none() && near_ready.is_none() && world.game().loading_readiness().ready {
                near_ready = Some(capture.started.elapsed());
            }
            if (at.is_some() || near_ready.is_some()) && capture.targets > 0 && capture.backlog == 0
            {
                capture.finish();
                return Ok(near_ready);
            }
        }
        pace(frame.elapsed(), Duration::from_secs_f64(1.0 / FPS));
    }
}

fn pace(elapsed: Duration, budget: Duration) {
    std::thread::sleep(budget.saturating_sub(elapsed));
}
