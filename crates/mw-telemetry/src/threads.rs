//! 逐线程 CPU 采样（Linux 读 `/proc/self/task`）。其他平台返回空列表。
//!
//! 两次采样之间按时钟节拍差算出每个线程的 CPU 占用，100% 表示占满一个核。
//! 用来分辨瓶颈在主线程、流式加载线程还是网格线程。

use serde_json::{json, Value};
use std::collections::HashMap;
use std::time::Instant;

/// 内核时钟节拍：Linux 在常见架构上固定为每秒 100。
const TICKS_PER_SEC: f64 = 100.0;

#[derive(Clone, Debug, PartialEq)]
pub struct ThreadCpu {
    pub tid: u64,
    pub name: String,
    pub cpu_percent: f64,
    pub total_ms: u64,
}

/// 解析 `/proc/<pid>/task/<tid>/stat` 的一行：线程名和用户态加内核态节拍数。
/// 线程名放在括号里且可含空格与括号，所以从最后一个右括号起算后续字段。
pub fn parse_stat(line: &str) -> Option<(String, u64)> {
    let open = line.find('(')?;
    let close = line.rfind(')')?;
    let rest: Vec<&str> = line.get(close + 1..)?.split_whitespace().collect();
    // 右括号之后：状态是第 0 项，utime 与 stime 是第 11、12 项。
    let user: u64 = rest.get(11)?.parse().ok()?;
    let sys: u64 = rest.get(12)?.parse().ok()?;
    Some((line.get(open + 1..close)?.to_string(), user + sys))
}

#[derive(Default)]
pub struct ThreadSampler {
    prev: HashMap<u64, (u64, Instant)>,
    /// 上一次采样的时刻；两次采样之间新出现的线程从零算起。
    last: Option<Instant>,
    pub latest: Vec<ThreadCpu>,
}

impl ThreadSampler {
    pub fn sample(&mut self) {
        let Ok(dir) = std::fs::read_dir("/proc/self/task") else {
            return;
        };
        let now = Instant::now();
        let mut out = Vec::new();
        let mut seen = HashMap::new();
        for entry in dir.flatten() {
            let Some(tid) = entry
                .file_name()
                .to_str()
                .and_then(|s| s.parse::<u64>().ok())
            else {
                continue;
            };
            let Ok(text) = std::fs::read_to_string(entry.path().join("stat")) else {
                continue;
            };
            let Some((name, ticks)) = parse_stat(&text) else {
                continue;
            };
            let percent = match self.prev.get(&tid) {
                Some(&(before, at)) => {
                    let secs = (now - at).as_secs_f64().max(0.001);
                    (ticks.saturating_sub(before)) as f64 / TICKS_PER_SEC / secs * 100.0
                }
                None => match self.last {
                    Some(at) => {
                        ticks as f64 / TICKS_PER_SEC / (now - at).as_secs_f64().max(0.001) * 100.0
                    }
                    None => 0.0,
                },
            };
            seen.insert(tid, (ticks, now));
            out.push(ThreadCpu {
                tid,
                name,
                cpu_percent: (percent * 10.0).round() / 10.0,
                total_ms: (ticks as f64 * 1000.0 / TICKS_PER_SEC) as u64,
            });
        }
        out.sort_by(|a, b| {
            b.cpu_percent
                .total_cmp(&a.cpu_percent)
                .then(b.total_ms.cmp(&a.total_ms))
        });
        self.prev = seen;
        self.last = Some(now);
        self.latest = out;
    }

    pub fn to_json(&self) -> Value {
        let total: f64 = self.latest.iter().map(|t| t.cpu_percent).sum();
        json!({
            "supported": cfg!(target_os = "linux"),
            "process_cpu_percent": (total * 10.0).round() / 10.0,
            "threads": self.latest.iter().map(|t| json!({
                "tid": t.tid, "name": t.name, "cpu_percent": t.cpu_percent, "cpu_total_ms": t.total_ms,
            })).collect::<Vec<_>>(),
        })
    }
}
