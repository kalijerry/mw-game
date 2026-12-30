//! 共网工场机器的整域与分页保存对照。
//!
//! 用法：`cargo run --release --locked -p mw-headless --example machine_page_workload -- 临时父目录 [机器数] [轮数]`
//! 默认 100000 台、1 轮。在指定的已有目录下独占新建子目录，保留每轮的分代文件供复核。
//! 逐事件串行推进。`capture_us` 只量采集机器快照，`save_us` 从采集开始量到分代提交。
//! 读档从只读重开开始，含全部机器解码和位置索引重建。此处不清系统文件缓存。
//! 文件仅保存机器域，重开时按固定场景重新生成电网，游戏时钟仅供标记采样点。
//! 新文件字节包含清单和页目录，不含临时文件或底层文件系统写放大。
#![forbid(unsafe_code)]

mod machine_page_workload {
    pub(super) mod storage;
    pub(super) mod workload;
}

use machine_page_workload::storage::SaveRun;
use machine_page_workload::workload::{Stage, Workload};
use std::ffi::OsStr;
use std::fs;
use std::path::Path;

const MAX_MACHINES: usize = 100_000;

fn number(arg: Option<&OsStr>, name: &str, default: usize, max: usize) -> usize {
    let Some(arg) = arg else {
        return default;
    };
    arg
        .to_str()
        .and_then(|s| s.parse().ok())
        .filter(|n| (1..=max).contains(n))
        .unwrap_or_else(|| panic!("{name}须在 1..={max} 之间"))
}

fn run(parent: &Path, machines: usize, rounds: usize) {
    let layout = Workload::new(machines);
    let root = parent.join(format!("machine-page-workload-{}", std::process::id()));
    fs::create_dir(&root).unwrap_or_else(|err| panic!("新建 {} 失败：{err}", root.display()));
    println!(
        "machines={machines} rounds={rounds} branches={} min={:?} max={:?} \
         sim_threads=1 platform={}-{} cpu_threads={} dir={}",
        layout.branches(),
        layout.min,
        layout.max,
        std::env::consts::OS,
        std::env::consts::ARCH,
        std::thread::available_parallelism().map_or(0, usize::from),
        root.display()
    );
    for round in 1..=rounds {
        let mut live = layout.factory();
        layout.install(&mut live);
        layout.stock(&mut live);
        let mut runs = [
            SaveRun::new(root.join(format!("{round}-whole")), &layout, false),
            SaveRun::new(root.join(format!("{round}-paged")), &layout, true),
        ];
        // 每轮交换先后，避免每次都由同一写法先触碰快照和文件缓存。
        if round % 2 == 0 {
            runs.swap(0, 1);
        }
        for stage in Stage::ALL {
            layout.advance(&mut live, stage);
            layout.verify_production(&live, stage);
            let expected_pages = layout.changed_pages(stage);
            let samples = runs.each_mut().map(|run| {
                let sample = run.measure(&layout, &live);
                assert_eq!(
                    sample.written_pages,
                    if run.paged { expected_pages } else { 0 },
                    "{} 实际重写页数",
                    stage.name()
                );
                sample
            });
            for (run, sample) in runs.iter().zip(samples) {
                println!(
                    "round={round} stage={} mode={} game_ms={} active_machines={} changed_pages={} \
                     encoded_units={} written_pages={} new_bytes={} files={} capture_us={} save_us={} reopen_us={}",
                    stage.name(),
                    if run.paged { "paged" } else { "whole" },
                    live.plant.now_ms(),
                    layout.active_machines(stage),
                    expected_pages,
                    if run.paged { layout.pages() } else { 1 },
                    sample.written_pages,
                    sample.new_bytes,
                    sample.file_count,
                    sample.capture.as_micros(),
                    sample.save.as_micros(),
                    sample.reopen.as_micros(),
                );
            }
        }
    }
}

fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let usage = "用法：machine_page_workload 临时父目录 [机器数=100000] [轮数=1]";
    if args
        .first()
        .is_some_and(|arg| arg == "-h" || arg == "--help")
    {
        println!("{usage}");
        println!("整域编码单位为 1 个域，分页编码单位为机器空间页。每行在两种读回均核对后输出。");
        return;
    }
    assert!((1..=3).contains(&args.len()), "{usage}");
    let machines = number(
        args.get(1).map(|a| a.as_os_str()),
        "机器数",
        MAX_MACHINES,
        MAX_MACHINES,
    );
    let rounds = number(args.get(2).map(|a| a.as_os_str()), "轮数", 1, usize::MAX);
    run(Path::new(&args[0]), machines, rounds);
}
