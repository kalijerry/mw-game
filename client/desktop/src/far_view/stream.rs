//! 全高度取样的工作线程和有序增量。新机位可中断旧计划，但已入队的上传不可跳过。

pub(super) mod remote;

use super::tiles;
use glam::Vec3;
use mw_horizon::{
    orbit::{Coverage, View},
    Aerial,
};
use mw_play::FarSource;
use std::sync::mpsc::{channel, sync_channel, Receiver, Sender, SyncSender, TryRecvError};
use std::sync::Arc;
use std::time::Instant;

use super::Snapshot;
type Request = (u64, View, Coverage, Arc<Snapshot>);

pub(super) struct Stream {
    send: Sender<Request>,
    builds: Arc<Snapshot>,
    coverage: Coverage,
    ready: Receiver<Update>,
    pub(super) wanted: Option<View>,
    revision: u64,
    complete: u64,
}

struct Update {
    revision: u64,
    batch: Aerial,
    done: bool,
}

fn moved(a: View, b: View) -> bool {
    // 低空走动和跳跃不逐格重建计划。视锥变窄时，转向门槛也相应缩小。
    let margin = (a.height * 0.025).max(32.) as u64;
    let turn = 0.0005 * a.fov_y.clamp(0.2, 1.).powi(2);
    a.size != b.size
        || (a.fov_y - b.fov_y).abs() > 0.01
        || (a.height - b.height).abs() > (a.height * 0.025).max(8.)
        || (0..2).any(|i| a.center[i].abs_diff(b.center[i]) > margin)
        || Vec3::from(a.forward).dot(Vec3::from(b.forward)) < 1. - turn
}

impl Stream {
    pub fn start(terrain: Arc<dyn FarSource>) -> Option<Stream> {
        let (send, requests) = channel();
        let (reply, ready) = sync_channel(1);
        std::thread::Builder::new()
            .name("aerial-terrain".into())
            .spawn(move || run(terrain.as_ref(), requests, reply))
            .ok()?;
        Some(Stream {
            send,
            builds: Arc::default(),
            ready,
            wanted: None,
            coverage: Coverage::default(),
            revision: 0,
            complete: 0,
        })
    }

    pub fn buildings(&mut self, snapshot: &Arc<Snapshot>) {
        if !Arc::ptr_eq(&self.builds, snapshot) {
            self.wanted = None;
            self.builds = snapshot.clone();
        }
    }

    pub fn coverage(&mut self, coverage: Coverage) {
        if self.coverage != coverage {
            self.coverage = coverage;
            self.wanted = None;
        }
    }

    pub fn update(&mut self, view: View, pending: &mut Option<Aerial>, wait: bool) -> bool {
        if self.wanted.is_none_or(|last| moved(last, view)) {
            self.revision += 1;
            self.wanted = Some(view);
            if self
                .send
                .send((self.revision, view, self.coverage, self.builds.clone()))
                .is_err()
            {
                return false;
            }
        }
        // 每个增量都必须按发送顺序上传。未绘制上一帧时不能覆盖它的待传像素。
        while self.complete != self.revision && (wait || pending.is_none()) {
            let next = if wait {
                self.ready.recv().ok()
            } else {
                match self.ready.try_recv() {
                    Ok(update) => Some(update),
                    Err(TryRecvError::Empty) => return true,
                    Err(TryRecvError::Disconnected) => return false,
                }
            };
            let Some(update) = next else { return false };
            if update.done {
                self.complete = update.revision;
            }
            if let Some(previous) = pending.as_mut() {
                previous.origin = update.batch.origin;
                previous.links = update.batch.links;
                previous.tiles.extend(update.batch.tiles);
            } else {
                *pending = Some(update.batch);
            }
        }

        true
    }
}

// 将当前批次分给固定数量的线程。每个线程只读世界取样器，回复按槽位归并。
fn run(terrain: &dyn FarSource, requests: Receiver<Request>, reply: SyncSender<Update>) {
    let max_workers = if terrain.definition_digest().is_some() {
        4
    } else {
        8
    };
    let count =
        (std::thread::available_parallelism().map_or(1, usize::from) / 2).clamp(1, max_workers);
    let stats = std::env::var_os("MW_AERIAL_STATS").is_some();
    std::thread::scope(|scope| {
        let mut pool = Vec::new();
        for _ in 0..count {
            let (jobs, queue) = channel::<(u32, mw_horizon::orbit::Node)>();
            let (sender, result) = channel();
            scope.spawn(move || {
                while let Ok((slot, n)) = queue.recv() {
                    let pixels = tiles::sample(n, |x, z| terrain.aerial_step(x, z, 1 << n.level));
                    if sender.send((slot, n, pixels)).is_err() {
                        break;
                    }
                }
            });
            pool.push((jobs, result));
        }
        let mut cache = tiles::Cache::default();
        let mut recent = tiles::Recent::default();
        let mut last = Arc::default();
        let mut request = requests.recv().ok();
        while let Some(next) = request {
            let (revision, view, coverage, builds) = requests.try_iter().last().unwrap_or(next);
            if !Arc::ptr_eq(&last, &builds) {
                cache = tiles::Cache::default();
                last = builds.clone();
            }
            cache.coverage = coverage;
            let start = Instant::now();
            let mut pages = cache.select(view);
            let mut total = 0;
            let mut sampled = 0;
            loop {
                let batch = pages.batch(&mut cache);
                let mut missing = 0;
                let mut tiles = Vec::with_capacity(batch.len());
                for &(_, slot, n) in batch {
                    if let Some(data) = recent.get(&n) {
                        let mut pixels = data.to_vec();
                        builds.paint(n, &mut pixels);
                        tiles.push((slot, pixels));
                    } else {
                        if pool[missing % count].0.send((slot, n)).is_err() {
                            return;
                        }
                        missing += 1;
                    }
                }
                for i in 0..missing {
                    let Ok((slot, n, mut pixels)) = pool[i % count].1.recv() else {
                        return;
                    };
                    recent.remember(&n, &pixels);
                    builds.paint(n, &mut pixels);
                    tiles.push((slot, pixels));
                }
                sampled += missing;
                if stats && total == 0 {
                    eprintln!(
                        "远景首批 {} 张，取样耗时 {:?}",
                        tiles.len(),
                        start.elapsed()
                    );
                }
                total += tiles.len();
                let done = pages.done();
                let batch = Aerial {
                    origin: pages.origin,
                    links: pages.links.clone(),
                    tiles,
                };
                if reply
                    .send(Update {
                        revision,
                        batch,
                        done,
                    })
                    .is_err()
                {
                    return;
                }
                if done {
                    if stats {
                        eprintln!(
                            "远景地表共 {} 张，待上传 {total} 张，新取 {sampled} 张，交付耗时 {:?}",
                            pages.links.len(),
                            start.elapsed()
                        );
                    }
                    request = requests.recv().ok();
                    break;
                }
                if let Ok(new) = requests.try_recv() {
                    request = Some(new);
                    break;
                }
            }
        }
    });
}
