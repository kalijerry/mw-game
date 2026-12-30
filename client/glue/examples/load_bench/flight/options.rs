//! 飞行基准参数，沿用加载基准的视距、线程、种子与输出配置。

use mw_play::bench::{parse_args, BenchConfig};
use mw_world::CHUNK_SIZE;
use std::time::Duration;

pub(super) const HELP: &str =
    "load_bench flight [--distance 格] [--speed 格/秒] [--height 相对出生点的格数]
    [--radius 区块] [--radius-v 区块] [--threads 线程列表] [--seed 种子]
    [--runs 次数] [--timeout-secs 秒] [--out JSON路径] [--md Markdown路径]";

pub(super) struct Config {
    pub(super) bench: BenchConfig,
    pub(super) distance: f64,
    pub(super) speed: f64,
    pub(super) height: f64,
}

impl Config {
    pub(super) fn parse(args: &[String]) -> Result<Self, String> {
        let mut shared = [
            "--runs",
            "1",
            "--threads",
            "2",
            "--radius",
            "4",
            "--radius-v",
            "2",
        ]
        .map(String::from)
        .to_vec();
        let (mut distance, mut speed, mut height) = (1024.0, 22.0, 24.0);
        let mut args = args.iter();
        while let Some(flag) = args.next() {
            let value = args.next().ok_or_else(|| format!("{flag} 缺少取值"))?;
            match flag.as_str() {
                "--distance" => distance = number(flag, value, f64::from(CHUNK_SIZE), 100_000.)?,
                "--speed" => speed = number(flag, value, 1., 200.)?,
                "--height" => height = number(flag, value, 0., 64.)?,
                "--radius" | "--radius-v" | "--threads" | "--seed" | "--runs"
                | "--timeout-secs" | "--out" | "--md" => {
                    shared.extend([flag.clone(), value.clone()]);
                }
                _ => return Err(format!("未知飞行参数 {flag}\n{HELP}")),
            }
        }
        let bench = parse_args(&shared)?;
        let [max_h, max_v] = mw_net_glue::MAX_OWNER_VIEW.map(i32::from);
        if !(2..=max_h).contains(&bench.radius_h) || !(1..=max_v).contains(&bench.radius_v) {
            return Err(format!(
                "水平视距须在 2..={max_h}，垂直视距须在 1..={max_v}"
            ));
        }
        if bench.timeout_secs == 0 {
            return Err("--timeout-secs 必须大于 0".into());
        }
        Ok(Self {
            bench,
            distance,
            speed,
            height,
        })
    }

    pub(super) fn timeout(&self) -> Duration {
        Duration::from_secs(self.bench.timeout_secs)
    }
}

fn number(flag: &str, value: &str, min: f64, max: f64) -> Result<f64, String> {
    value
        .parse()
        .ok()
        .filter(|n| (min..=max).contains(n))
        .ok_or_else(|| format!("{flag} 须在 {min}..={max}，收到 {value}"))
}
