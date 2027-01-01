//! 高空取样的工作线程和有序增量。新机位可中断旧计划，但已入队的上传不可跳过。

use super::tiles;
use glam::Vec3;
use mw_horizon::{orbit::View, Aerial};
use mw_play::FarTerrain;
use std::sync::mpsc::{channel, sync_channel, Receiver, Sender, SyncSender, TryRecvError};
use std::sync::Arc;
use std::time::Instant;

pub(super) struct Stream {
    send: Sender<(u64, View)>,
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
    let margin = (a.height * 0.025) as u64;
    a.size != b.size
        || (a.fov_y - b.fov_y).abs() > 0.01
        || (a.height - b.height).abs() > a.height * 0.025
        || (0..2).any(|i| a.center[i].abs_diff(b.center[i]) > margin)
        || Vec3::from(a.forward).dot(Vec3::from(b.forward)) < 0.9995
}

impl Stream {
    pub fn start(terrain: Arc<FarTerrain>) -> Option<Stream> {
        let (send, requests) = channel();
        let (reply, ready) = sync_channel(1);
        std::thread::Builder::new()
            .name("aerial-terrain".into())
            .spawn(move || run(&terrain, requests, reply))
            .ok()?;
        Some(Stream {
            send,
            ready,
            wanted: None,
            revision: 0,
            complete: 0,
        })
    }

    pub fn update(&mut self, view: View, pending: &mut Option<Aerial>, wait: bool) -> bool {
        if self.wanted.is_none_or(|last| moved(last, view)) {
            self.revision += 1;
            self.wanted = Some(view);
            if self.send.send((self.revision, view)).is_err() {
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
fn run(terrain: &FarTerrain, requests: Receiver<(u64, View)>, reply: SyncSender<Update>) {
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
        let mut request = requests.recv().ok();
        while let Some((revision, view)) = request {
            let (revision, view) = requests.try_iter().last().unwrap_or((revision, view));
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
                        tiles.push((slot, data.to_vec()));
                    } else {
                        if pool[missing % count].0.send((slot, n)).is_err() {
                            return;
                        }
                        missing += 1;
                    }
                }
                for i in 0..missing {
                    let Ok((slot, n, pixels)) = pool[i % count].1.recv() else {
                        return;
                    };
                    recent.remember(&n, &pixels);
                    tiles.push((slot, pixels));
                }
                sampled += missing;
                if stats && total == 0 {
                    eprintln!(
                        "高空首批 {} 张，取样耗时 {:?}",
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
                            "高空地表共 {} 张，待上传 {total} 张，新取 {sampled} 张，交付耗时 {:?}",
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
