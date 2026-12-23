//! 同一个世界，现在的单机与“本地服务器加客户端”各跑一遍，比每帧耗时、铺满时间和内存。
//! 默认忽略。每次只跑一种，免得互相影响内存：
//! `HOST=game|local HOST_VIEW=8 HOST_SECS=30 [HOST_WORLD=存档目录] \
//!  cargo test --release -p mw-net --test host_compare -- --ignored --nocapture`
//!
//! 给 `HOST_WORLD` 时用那份存档的副本，否则现建一个。不含画面，只算主线程的游戏逻辑。
mod host_yard;

use glam::Vec2;
use host_yard::Host;
use mw_network::authority::create_world;
use mw_play::VoxelGame;
use mw_player::{FrameInput, MoveInput};
use mw_stream::StreamConfig;
use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

const SEED: i64 = 123;
const FRAME: Duration = Duration::from_micros(16_667);

fn env<T: std::str::FromStr>(name: &str, default: T) -> T {
    let set = std::env::var(name).ok();
    set.and_then(|v| v.parse().ok()).unwrap_or(default)
}

fn has_proc() -> bool {
    Path::new("/proc/self/status").is_file()
}

fn status(key: &str) -> Option<f64> {
    let text = std::fs::read_to_string("/proc/self/status").ok()?;
    let line = text.lines().find(|l| l.starts_with(key))?;
    let kib = line.split_whitespace().nth(1)?.parse::<f64>().ok()?;
    Some(kib / 1024.)
}

/// 解析 `ps -o time=` 输出的累计 CPU 时间（`[[dd-]hh:]mm:ss[.frac]`），返回秒。
fn parse_ps_time(raw: &str) -> Option<f64> {
    let (days, rest) = match raw.trim().split_once('-') {
        Some((d, r)) => (d.parse::<f64>().ok()?, r),
        None => (0., raw.trim()),
    };
    let parts: Vec<&str> = rest.split(':').collect();
    let secs = match parts.as_slice() {
        [m, s] => m.parse::<f64>().ok()? * 60. + s.parse::<f64>().ok()?,
        [h, m, s] => {
            h.parse::<f64>().ok()? * 3600. + m.parse::<f64>().ok()? * 60. + s.parse::<f64>().ok()?
        }
        _ => return None,
    };
    Some(days * 86_400. + secs)
}

/// 调用 `ps -o rss=,time= -p <pid>` 采样当前 RSS（MiB）与累计 CPU 时间（秒）。
fn sample_ps() -> (f64, f64) {
    let pid = std::process::id().to_string();
    let out = std::process::Command::new("ps")
        .args(["-o", "rss=,time=", "-p", &pid])
        .output()
        .ok();
    let Some(out) = out.filter(|o| o.status.success()) else {
        return (0., 0.);
    };
    let text = String::from_utf8_lossy(&out.stdout);
    let mut cols = text.split_whitespace();
    let rss_mib = cols
        .next()
        .and_then(|s| s.parse::<f64>().ok())
        .map_or(0., |kib| kib / 1024.);
    let cpu_s = cols.next().and_then(parse_ps_time).unwrap_or(0.);
    (rss_mib, cpu_s)
}

fn rss_mib() -> f64 {
    status("VmRSS").unwrap_or_else(|| sample_ps().0)
}

/// 本进程至今用掉的处理器时间，秒。
fn cpu() -> f64 {
    if let Ok(text) = std::fs::read_to_string("/proc/self/stat") {
        let rest = text.rsplit(')').next().unwrap_or_default();
        let field = |n| rest.split_whitespace().nth(n)?.parse::<f64>().ok();
        return (field(11).unwrap_or(0.) + field(12).unwrap_or(0.)) / 100.;
    }
    sample_ps().1
}

fn spread(what: &str, mut v: Vec<f64>) {
    if v.is_empty() {
        println!("  {what}：没有样本");
        return;
    }
    v.sort_by(f64::total_cmp);
    let at = |p: f64| v[((v.len() - 1) as f64 * p) as usize];
    let mean = v.iter().sum::<f64>() / v.len() as f64;
    println!(
        "  {what}：均值 {mean:.2}，中位 {:.2}，P99 {:.2}，最大 {:.2} 毫秒（{} 次）",
        at(0.5),
        at(0.99),
        at(1.),
        v.len()
    );
}

fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap().flatten() {
        let next = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_tree(&entry.path(), &next);
        } else {
            std::fs::copy(entry.path(), next).unwrap();
        }
    }
}

#[test]
#[ignore = "手动对比两种宿主"]
fn host_compare() {
    let kind: String = env("HOST", "game".into());
    let secs: u64 = env("HOST_SECS", 30);
    let view: i32 = env("HOST_VIEW", 8);
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("world");
    match std::env::var_os("HOST_WORLD") {
        Some(from) => copy_tree(&PathBuf::from(from), &dir),
        None => drop(create_world(&dir, SEED).unwrap()),
    }
    let cfg = StreamConfig {
        radius_h: view,
        radius_v: env("HOST_VIEW_V", 4),
        ..Default::default()
    };
    let proc_fs = has_proc();
    let base = rss_mib();
    let mut peak = base;
    let mut sampled_at = Instant::now();
    let opened = Instant::now();
    let (mut host, mut game) = if kind == "local" {
        let (host, game) = Host::open(&dir, cfg);
        (Some(host), game)
    } else {
        let saved = mw_play::read_saved_pack_config(&dir);
        (
            None,
            VoxelGame::open_with_packs(
                &mw_scene::voxel::models::Models::default(),
                Some(dir),
                SEED,
                cfg,
                Default::default(),
                saved,
            )
            .unwrap(),
        )
    };
    println!(
        "== {kind} 视距 {view}，打开 {:.0} 毫秒",
        opened.elapsed().as_secs_f64() * 1e3
    );

    // 先站着等铺满：两秒没有新区块就算满了。
    let (mut most, mut grew) = (0, Instant::now());
    let mut full = 0.;
    let (mut load, mut walk) = (Vec::new(), Vec::new());
    let mut walking: Option<(Instant, f64)> = None;
    let mut last = Instant::now();
    let mut dug = 0;
    loop {
        let dt = last.elapsed().as_secs_f32().min(0.1);
        last = Instant::now();
        if let Some(host) = &mut host {
            host.before(&mut game);
        }
        let mut input = FrameInput::default();
        if let Some((since, _)) = walking {
            let t = since.elapsed().as_secs_f32();
            input.mouse_delta = Vec2::new(0.4 * dt / game.player().cfg.sensitivity, 0.);
            input.movement = MoveInput {
                forward: 1.,
                sprint: true,
                jump: t % 2. < 0.1,
                ..Default::default()
            };
            if t > (dug + 1) as f32 {
                dug += 1;
                if let Some(host) = &mut host {
                    host.dig(&game, dug);
                }
            }
        }
        game.frame(&input, dt);
        if let Some(host) = &mut host {
            host.after(&game);
        }
        let ms = last.elapsed().as_secs_f64() * 1e3;
        match walking {
            None => {
                load.push(ms);
                let now = game.loaded_chunks().len();
                if now > most {
                    (most, grew) = (now, Instant::now());
                    full = opened.elapsed().as_secs_f64();
                }
                if most > 0 && grew.elapsed() > Duration::from_secs(2) {
                    let rss = rss_mib();
                    peak = peak.max(rss);
                    println!("  铺满 {most} 块用 {full:.2} 秒，内存 {rss:.0} MB（起点 {base:.0}）");
                    walking = Some((Instant::now(), cpu()));
                }
                assert!(opened.elapsed() < Duration::from_secs(120), "两分钟没铺满");
            }
            Some((since, before)) => {
                walk.push(ms);
                if !proc_fs && sampled_at.elapsed() >= Duration::from_secs(1) {
                    peak = peak.max(rss_mib());
                    sampled_at = Instant::now();
                }
                if since.elapsed() > Duration::from_secs(secs) {
                    let used = (cpu() - before) / since.elapsed().as_secs_f64();
                    println!("  走动期间平均占 {used:.2} 个核");
                    break;
                }
            }
        }
        std::thread::sleep(FRAME.saturating_sub(last.elapsed()));
    }
    spread("铺世界时每帧", load);
    spread("走动时每帧", walk);
    let end_rss = rss_mib();
    peak = peak.max(end_rss);
    let (peak_label, peak_mb) = match status("VmHWM") {
        Some(hwm) => ("峰值", hwm),
        None => ("峰值（采样）", peak),
    };
    println!(
        "  结束时 {} 块，内存 {end_rss:.0} MB，{peak_label} {peak_mb:.0} MB",
        game.loaded_chunks().len(),
    );
    if let Some(host) = &mut host {
        spread(
            "服务端每拍",
            std::mem::take(&mut *host.ticks.lock().unwrap()),
        );
        spread("挖一格到确认", std::mem::take(&mut host.acks));
        println!("  没回的操作 {}", host.sent.len());
    }
}
