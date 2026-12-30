//! 地图分区域存盘。每个世界的读写由一个后台线程串行执行。

mod background;
mod worker;

use super::persist::is_main;
use mw_map::MapCache;
use mw_ui::i18n::tr_args;
use std::collections::{BTreeMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;
use worker::{Done, Job, Snapshots, Worker};

const HOT_MAPS: usize = 2;

#[derive(Clone, PartialEq, Eq)]
struct ReadRequest {
    slug: String,
    generation: u64,
}

enum Active {
    Read(ReadRequest),
    Write(Arc<Snapshots>),
}

/// 地图文件的读写。每个实例只服务一个世界。
pub(super) struct MapStore {
    dir: Option<PathBuf>,
    worker: Option<Worker>,
    active: Option<Active>,
    pending: Snapshots,
    /// 失败的区域保留最新一份，下一次存盘再试。
    retry: Snapshots,
    generation: u64,
    request: Option<ReadRequest>,
    loaded: Option<MapCache>,
    read_retry_at: Option<Instant>,
    /// 只有完整加载过的非活动维度才会留在这里。
    hot: VecDeque<(String, MapCache)>,
}

fn prefix(slug: &str) -> String {
    if is_main(slug) {
        "map".into()
    } else {
        format!("map.{slug}")
    }
}

impl MapStore {
    pub fn new(dir: Option<PathBuf>) -> Self {
        Self {
            dir,
            worker: None,
            active: None,
            pending: BTreeMap::new(),
            retry: BTreeMap::new(),
            generation: 0,
            request: None,
            loaded: None,
            read_retry_at: None,
            hot: VecDeque::new(),
        }
    }

    /// 初始化时同步加载。普通切维走 `switch`。
    pub fn load(&mut self, slug: &str) -> MapCache {
        self.collect(true);
        let Some(dir) = &self.dir else {
            return MapCache::default();
        };
        let prefix = prefix(slug);
        worker::load(dir, &prefix, self.snapshots(&prefix))
    }

    /// 提交旧维度的改动，取回新维度的热缓存或请求后台读取。
    pub fn switch(&mut self, old: &str, cache: &mut MapCache, new: &str) -> Vec<String> {
        let mut errors = self.collect(false);
        let next = self
            .hot
            .iter()
            .position(|(slug, _)| slug == new)
            .and_then(|index| self.hot.remove(index))
            .map(|(_, cache)| cache);

        // 冷加载中的占位缓存不入队，完整的缓存才可在下次切回时直接使用。
        if self.request.take().is_none() {
            self.queue(old, cache);
            self.hot.push_back((old.into(), std::mem::take(cache)));
            if self.hot.len() > HOT_MAPS {
                self.hot.pop_front();
            }
        }
        self.loaded = None;
        self.generation = self.generation.wrapping_add(1);
        if next.is_none() && self.dir.is_some() {
            self.request = Some(ReadRequest {
                slug: new.into(),
                generation: self.generation,
            });
        }
        *cache = next.unwrap_or_default();
        self.requeue_failed();
        errors.extend(self.pump());
        self.report(errors)
    }

    /// 推进后台任务，只接收当前维度的最新加载结果。
    pub fn poll(&mut self, slug: &str, cache: &mut MapCache) -> (bool, Vec<String>) {
        let mut errors = self.collect(false);
        let loaded = match self.request.as_ref() {
            Some(request) if request.slug == slug => self.loaded.take(),
            _ => None,
        };
        let installed = loaded.is_some();
        if let Some(loaded) = loaded {
            *cache = loaded;
            self.request = None;
        }
        errors.extend(self.pump());
        (installed, self.report(errors))
    }

    /// 冷缓存就绪前暂缓采集，以免加载结果覆盖刚采到的列。
    pub fn loading(&self) -> bool {
        self.request.is_some()
    }

    /// 存下改过的区域。耐久保存等全部落盘，只报告重试后仍然失败的文件。
    pub fn save(&mut self, slug: &str, cache: &mut MapCache, durable: bool) -> Vec<String> {
        let mut errors = self.collect(durable);
        if durable {
            errors.clear();
        }
        self.queue(slug, cache);
        self.requeue_failed();
        if durable {
            errors.extend(self.collect(true));
        } else {
            errors.extend(self.pump());
        }
        self.report(errors)
    }

    fn queue(&mut self, slug: &str, cache: &mut MapCache) {
        if self.dir.is_none() {
            return;
        }
        let prefix = prefix(slug);
        for ((x, z), region) in cache.take_changed() {
            let path = PathBuf::from(format!("{prefix}.{x}.{z}.bin"));
            self.pending.insert(path, region);
        }
    }

    fn requeue_failed(&mut self) {
        for (path, region) in std::mem::take(&mut self.retry) {
            self.pending.entry(path).or_insert(region);
        }
    }

    fn report(&self, mut errors: Vec<String>) -> Vec<String> {
        let Some(dir) = self.dir.as_deref() else {
            return Vec::new();
        };
        errors.sort();
        errors.dedup();
        errors.into_iter().map(|err| report(dir, &err)).collect()
    }
}

fn report(dir: &Path, err: &str) -> String {
    let msg = tr_args(
        "desk.persist.map_write",
        &[("path", &dir.display().to_string()), ("err", err)],
    );
    eprintln!("{msg}");
    msg
}

impl Drop for MapStore {
    /// 离开世界时等已提交的读写及排队的写盘完成。
    fn drop(&mut self) {
        self.collect(true);
        if let Some(worker) = self.worker.take() {
            drop(worker.jobs);
            let _ = worker.thread.join();
        }
    }
}

#[cfg(test)]
mod tests;
