//! 逐代报告存储量和同步提交延迟，区分逻辑字节、文件长度变化和进程 I/O。

use super::workload::{Backend, REGISTERED};
use super::Result;
use mw_player_db::FILE;
use std::collections::BTreeMap;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::Path;

#[derive(Clone, Copy, Default)]
pub(super) struct ProcessIo {
    wchar: Option<u64>,
    write_bytes: Option<u64>,
}

impl ProcessIo {
    #[cfg(target_os = "linux")]
    pub(super) fn read() -> Self {
        let Ok(counters) = fs::read_to_string("/proc/self/io") else {
            return Self::default();
        };
        let value = |name: &str| {
            counters.lines().find_map(|line| {
                let text = line.strip_prefix(name)?.strip_prefix(':')?;
                text.trim().parse().ok()
            })
        };
        Self {
            wchar: value("wchar"),
            write_bytes: value("write_bytes"),
        }
    }

    #[cfg(not(target_os = "linux"))]
    pub(super) fn read() -> Self {
        Self::default()
    }

    pub(super) fn delta(self, before: Self) -> Self {
        let diff = |after: Option<u64>, before: Option<u64>| after?.checked_sub(before?);
        Self {
            wchar: diff(self.wchar, before.wchar),
            write_bytes: diff(self.write_bytes, before.write_bytes),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct DbFootprint(u64);

impl DbFootprint {
    pub(super) fn read(dir: &Path, backend: Backend) -> Result<Self> {
        if backend == Backend::Files {
            return Ok(Self(0));
        }
        let mut bytes = fs::metadata(dir.join(FILE))?.len();
        for suffix in ["-wal", "-shm"] {
            match fs::metadata(dir.join(format!("{FILE}{suffix}"))) {
                Ok(meta) => bytes += meta.len(),
                Err(error) if error.kind() == ErrorKind::NotFound => {}
                Err(error) => return Err(error.into()),
            }
        }
        Ok(Self(bytes))
    }

    pub(super) fn delta(self, before: Self) -> i128 {
        i128::from(self.0) - i128::from(before.0)
    }
}

// 只在采样完成后扫描一次。不可变分片按生产文件名 p.<玩家>.<世界代>.<校验>.mwp 分组。
pub(super) fn file_shards(dir: &Path) -> Result<BTreeMap<u64, (u64, u64)>> {
    let mut sizes = BTreeMap::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name();
        let Some(name) = name.to_str().and_then(|name| name.strip_suffix(".mwp")) else {
            continue;
        };
        let generation = name
            .split('.')
            .nth(2)
            .ok_or_else(|| io::Error::other("玩家分片缺少世界代"))?
            .parse()?;
        let (count, bytes) = sizes.entry(generation).or_insert((0, 0));
        *count += 1;
        *bytes += entry.metadata()?.len();
    }
    Ok(sizes)
}

pub(super) struct Sample {
    pub(super) generation: u64,
    pub(super) ack_us: u128,
    pub(super) index_bytes: usize,
    pub(super) backend_delta_bytes: i128,
    pub(super) io_delta: ProcessIo,
}

pub(super) fn header() {
    println!(
        "backend,registered,active,round,generation,checkpoint_ack_us,logical_shard_bytes,\
         index_bytes,backend_file_len_delta_bytes,process_wchar_bytes,process_write_bytes"
    );
}

pub(super) fn report(active: u64, backend: Backend, samples: &[Sample], file_samples: &[Sample]) {
    let backend = match backend {
        Backend::Files => "files",
        Backend::Database => "database",
    };
    let metric = |value: Option<u64>| value.map_or(String::new(), |bytes| bytes.to_string());
    for (round, (sample, file)) in samples.iter().zip(file_samples).enumerate() {
        // 两种后端用同一分片编码和输入。用文件分片长度报告共同的逻辑负载。
        println!(
            "{backend},{REGISTERED},{active},{},{},{},{},{},{},{},{}",
            round + 1,
            sample.generation,
            sample.ack_us,
            file.backend_delta_bytes,
            sample.index_bytes,
            sample.backend_delta_bytes,
            metric(sample.io_delta.wchar),
            metric(sample.io_delta.write_bytes)
        );
    }
    let mut latency: Vec<_> = samples.iter().map(|sample| sample.ack_us).collect();
    latency.sort_unstable();
    let percentile = |pct: usize| latency[(latency.len() * pct).div_ceil(100) - 1];
    eprintln!(
        "backend={backend} active={active} samples={} checkpoint_ack_us p50={} p95={} p99={} max={} reopened_players={REGISTERED}",
        latency.len(),
        percentile(50),
        percentile(95),
        percentile(99),
        percentile(100)
    );
}
