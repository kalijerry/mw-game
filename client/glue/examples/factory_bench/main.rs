//! 超大工厂性能基准：按固定种子摆一座工厂，经进程内服务量模拟、画面逻辑、内存、存读档和流量。
//!
//! 只作测试用。一般经 `tools/factory_bench.py` 运行。
//! cargo run --release -p mw-net-glue --features headless --example factory_bench -- \
//!     --generate --machines 1000 --dir 空目录 [--seed 2026]     摆好工厂并存盘
//!     --machines 1000 --dir 存档副本 [--ticks 400] [--warmup 100] [--out 结果.json]     量一遍

mod alloc;
mod build;
mod layout;
mod measure;

use std::path::PathBuf;

fn main() -> Result<(), String> {
    let mut opt = measure::Options {
        machines: 1000,
        seed: 2026,
        warmup: 100,
        ticks: 400,
    };
    let mut generate = false;
    let (mut dir, mut out) = (None::<PathBuf>, None::<PathBuf>);
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        if flag == "--generate" {
            generate = true;
            continue;
        }
        let value = args.next().ok_or(format!("{flag} 缺少参数"))?;
        let number = || value.parse::<usize>().map_err(|e| format!("{flag}: {e}"));
        match flag.as_str() {
            "--machines" => opt.machines = number()?,
            "--ticks" => opt.ticks = number()?.max(1),
            "--warmup" => opt.warmup = number()?,
            "--seed" => opt.seed = number()? as i64,
            "--dir" => dir = Some(value.into()),
            "--out" => out = Some(value.into()),
            _ => return Err(format!("未知参数 {flag}")),
        }
    }
    let dir = dir.ok_or("需要 --dir 空目录")?;
    let work = if generate {
        measure::generate
    } else {
        measure::run
    };
    let result = work(&dir, &opt)?.to_string();
    match out {
        Some(path) => std::fs::write(path, result).map_err(|e| e.to_string()),
        None => {
            println!("{result}");
            Ok(())
        }
    }
}
