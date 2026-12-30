//! 扫描、解码和落盘操作，供地图后台线程与初始同步加载使用。
//!
//! 主维度保存为 `map.<rx>.<rz>.bin`，其余维度为 `map.<slug>.<rx>.<rz>.bin`。
//! 文件不在存档清单内，孤儿回收不碰。

use mw_map::{MapCache, Region, RegionPos};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::thread::JoinHandle;

pub(super) type Snapshots = BTreeMap<PathBuf, Arc<Region>>;
pub(super) type ReadSnapshots = Vec<(RegionPos, Arc<Region>)>;

pub(super) enum Job {
    Read {
        prefix: String,
        snapshots: ReadSnapshots,
    },
    Write(Arc<Snapshots>),
}

pub(super) enum Done {
    Read(MapCache),
    Write(Vec<(PathBuf, String)>),
}

pub(super) struct Worker {
    pub(super) jobs: Sender<Job>,
    pub(super) done: Receiver<Done>,
    pub(super) thread: JoinHandle<()>,
}

pub(super) fn spawn(dir: PathBuf) -> std::io::Result<Worker> {
    let (jobs, todo) = channel();
    let (report, done) = channel();
    let thread = std::thread::Builder::new()
        .name("map-io".into())
        .spawn(move || {
            for job in todo {
                let result = match job {
                    Job::Read { prefix, snapshots } => Done::Read(load(&dir, &prefix, snapshots)),
                    Job::Write(batch) => Done::Write(write_batch(&dir, &batch)),
                };
                if report.send(result).is_err() {
                    break;
                }
            }
        })?;
    Ok(Worker { jobs, done, thread })
}

/// 区域坐标是完整的 64 位值。只收指定维度的正式区域文件。
pub(super) fn region_pos(name: &str, prefix: &str) -> Option<RegionPos> {
    let rest = name.strip_prefix(prefix)?.strip_prefix('.')?;
    let (x, z) = rest.strip_suffix(".bin")?.split_once('.')?;
    Some((x.parse().ok()?, z.parse().ok()?))
}

pub(super) fn load(dir: &Path, prefix: &str, snapshots: ReadSnapshots) -> MapCache {
    let mut cache = MapCache::default();
    let snapshots: BTreeMap<_, _> = snapshots.into_iter().collect();
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let Some(at) = entry
            .file_name()
            .to_str()
            .and_then(|n| region_pos(n, prefix))
        else {
            continue;
        };
        if snapshots.contains_key(&at) {
            continue;
        }
        match std::fs::read(entry.path()).map(|b| Region::from_bytes(&b)) {
            Ok(Some(region)) => cache.restore(at, region),
            bad => eprintln!("地图区域读不出 {}：{bad:?}", entry.path().display()),
        }
    }
    for (at, region) in snapshots {
        cache.restore(at, (*region).clone());
    }
    cache
}

fn write_batch(dir: &Path, batch: &Snapshots) -> Vec<(PathBuf, String)> {
    batch
        .iter()
        .filter_map(|(path, region)| {
            write(&dir.join(path), region)
                .err()
                .map(|err| (path.clone(), err.to_string()))
        })
        .collect()
}

fn write(path: &Path, region: &Region) -> std::io::Result<()> {
    let tmp = path.with_extension("bin.tmp");
    let mut file = std::fs::File::create(&tmp)?;
    file.write_all(&region.to_bytes())?;
    file.sync_all()?;
    std::fs::rename(tmp, path)
}
