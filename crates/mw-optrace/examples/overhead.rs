//! 每个打点花多少时间。
//!
//! `cargo run --release -p mw-optrace --example overhead`（关着的一档与没编进），
//! 加 `--features record` 量开着记录和编进但关掉。

use mw_optrace::{Action, Event, Kind, OpLog, AVAILABLE};
use std::hint::black_box;
use std::time::Instant;

const N: u64 = 10_000_000;

fn run(log: &OpLog) -> f64 {
    let start = Instant::now();
    for i in 0..N {
        let log = black_box(log);
        log.record(black_box(Event::new(Kind::Sent, i, Action::Attack)));
    }
    start.elapsed().as_nanos() as f64 / N as f64
}

fn base() -> f64 {
    let start = Instant::now();
    for i in 0..N {
        black_box(Event::new(Kind::Sent, i, Action::Attack));
    }
    start.elapsed().as_nanos() as f64 / N as f64
}

fn main() {
    let log = OpLog::default();
    let base = base();
    if !AVAILABLE {
        println!("没编进记录：每点 {:.2} 纳秒", (run(&log) - base).max(0.));
        return;
    }
    log.set_enabled(false);
    println!("编进但关着：每点 {:.2} 纳秒", (run(&log) - base).max(0.));
    log.set_enabled(true);
    println!("记录中：每点 {:.2} 纳秒", (run(&log) - base).max(0.));
}
