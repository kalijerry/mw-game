//! 单机内存斜率短测：本地服务加画面这边的真实帧，按存活字节斜率判断是否随时间上涨。
//! 正常门禁应平稳；负样例每帧故意留下一块内存，应报上涨，只用来验证检测器本身。
//! cargo run --release --locked -p mw-net-glue --features headless --example mem_slope -- --check
#![deny(missing_docs, unsafe_code)]

#[allow(dead_code)]
mod scale_curve {
    pub(super) mod alloc;
    pub(super) mod slope;
}

use scale_curve::alloc;
use scale_curve::slope;

use mw_net_glue::bench::Hosted;
use mw_play::bench::BenchHost;
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use slope::{json_line, judge, vm_rss_kb, Budget};

#[global_allocator]
static GLOBAL: alloc::CountingAlloc = alloc::CountingAlloc;

const LIMIT_PER_1K: f64 = 16.0 * 1024.0;

/// 进场后先走这么多帧，让区块和生物铺开。
const SETTLE: u32 = 600;
/// 负样例每帧留下的字节数。
const LEAK: usize = 64;

fn game_frames(b: Budget, leak: bool) -> Result<slope::Series, String> {
    let view = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let dir = std::env::temp_dir().join(format!("mw-mem-slope-{}-{leak}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    Hosted.create(&dir, 2026)?;
    let mut world = Hosted.open(&dir, view)?;
    let mut frame = || {
        world.frame(&FrameInput::default(), 0.05);
        std::thread::sleep(std::time::Duration::from_millis(2));
    };
    for _ in 0..SETTLE {
        frame();
    }
    let mut kept = Vec::new();
    let series = b.run(|_| {
        frame();
        if leak {
            kept.push(vec![1u8; LEAK]);
        }
    });
    drop(world);
    let _ = std::fs::remove_dir_all(&dir);
    Ok(series)
}

fn main() {
    let (mut check, mut out, mut b) = (false, None, Budget::DEFAULT);
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--check" => check = true,
            "--out" => out = args.next(),
            "--warmup" => b.warmup = args.next().unwrap().parse().unwrap(),
            "--ticks" => b.measure = args.next().unwrap().parse().unwrap(),
            _ => panic!("unknown option {arg}"),
        }
    }
    let cases = [("hosted_frames", false), ("probe_leak", true)];
    let (mut lines, mut failed) = (Vec::new(), false);
    for (name, expect) in cases {
        let series = game_frames(b, expect).expect("开本地服务");
        let v = judge(&series, LIMIT_PER_1K);
        println!(
            "{name}: live/1k刻={:.0}B r2={:.3} grew={} (期望上涨={expect})",
            v.live_per_1k, v.r2, v.grew
        );
        failed |= v.grew != expect;
        lines.push(json_line(name, expect, &v, vm_rss_kb()));
    }
    if let Some(path) = out {
        std::fs::write(path, lines.join("\n") + "\n").unwrap();
    }
    if check && failed {
        eprintln!("内存斜率检查未通过");
        std::process::exit(1);
    }
}
