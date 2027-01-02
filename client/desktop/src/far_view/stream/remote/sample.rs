//! 先拉低分辨率底图，再从近到远取细节；重复订阅只搬运新增外观和变化列。
use crate::block_colors::BlockColors;
use mw_horizon::{Bed, Cell, Field, CELL, SIZE};
use mw_net::far::{Disk, Key, Link, Reply, Tile, SIDE};
use mw_world::Coord;
use std::collections::{HashMap, VecDeque};
use std::sync::{
    mpsc::{Receiver, SyncSender, TryRecvError},
    Arc, Weak,
};
use std::time::{Duration, Instant};

struct Page {
    tile: Arc<Tile>,
    pixels: Vec<Cell>,
}

impl Page {
    fn new(tile: Arc<Tile>, colors: &BlockColors) -> Self {
        let key = tile.key();
        let [x, z] = key.origin().unwrap();
        let step = Coord::from(key.step);
        let pixels = (0..SIDE * SIDE)
            .map(|i| {
                let (y, name) = tile
                    .sample(
                        x + (i % SIDE) as Coord * step,
                        z + (i / SIDE) as Coord * step,
                    )
                    .unwrap();
                let color = colors.get(name).unwrap_or([128; 3]);
                let water = name.ends_with("water").then_some(Bed {
                    depth: 8,
                    color,
                    tone: 0,
                });
                Cell {
                    top: y as f32 + if water.is_some() { 0.775 } else { 1. },
                    color,
                    water,
                    tree: None,
                }
            })
            .collect();
        Self { tile, pixels }
    }
}

const STEPS: [u8; 3] = [4, 16, 64];

fn plan(center: [Coord; 2]) -> Vec<Key> {
    let origin = Field::origin_around(center);
    let mut out = Vec::new();
    for step in STEPS.into_iter().rev() {
        let span = Coord::from(step) * SIDE as Coord;
        let extent = SIZE as Coord * Coord::from(CELL) - 1;
        let bounds = |axis: usize| {
            let c = center[axis].div_euclid(span);
            let radius = if step == 4 { 2 } else { 4 };
            origin[axis].div_euclid(span).max(c - radius)
                ..=((origin[axis] + extent).div_euclid(span).min(c + radius))
        };
        for z in bounds(1) {
            for x in bounds(0) {
                out.push(Key { at: [x, z], step });
            }
        }
    }
    out.sort_by_key(|k| {
        let d = k.span();
        (
            std::cmp::Reverse(k.step),
            (k.at[0] * d + d / 2).abs_diff(center[0]) + (k.at[1] * d + d / 2).abs_diff(center[1]),
        )
    });
    out
}

fn build(pages: &HashMap<Key, Page>, center: [Coord; 2]) -> Field {
    let origin = Field::origin_around(center);
    // 最细层的每个分区只需查一次表，避免取样时逐格查三个哈希键。
    let span = SIDE as Coord * Coord::from(CELL);
    let [west, north] = origin.map(|v| v.div_euclid(span));
    let width = SIZE / SIDE + 1;
    let mut grid = Vec::with_capacity(width * width);
    for row in 0..width {
        for col in 0..width {
            let x = (west + col as Coord) * span;
            let z = (north + row as Coord) * span;
            grid.push(STEPS.into_iter().find_map(|step| {
                let d = Coord::from(step) * SIDE as Coord;
                let key = Key {
                    at: [x.div_euclid(d), z.div_euclid(d)],
                    step,
                };
                pages.get(&key).map(|p| (p, d - 1, step.trailing_zeros()))
            }));
        }
    }
    Field::build(origin, |x, z| {
        let col = (x.div_euclid(span) - west) as usize;
        let row = (z.div_euclid(span) - north) as usize;
        let (page, mask, shift) = grid[col + row * width].expect("粗层瓦片须覆盖整张图");
        let local = |v: Coord| ((v & mask) >> shift) as usize;
        page.pixels[local(x) + local(z) * SIDE]
    })
}

pub(super) fn run(
    link: Weak<Link>,
    colors: BlockColors,
    requests: Receiver<[Coord; 2]>,
    done: SyncSender<Option<Field>>,
) {
    let Ok(mut center) = requests.recv() else {
        return;
    };
    let mut pages: HashMap<Key, Page> = HashMap::new();
    let mut keys = plan(center);
    let mut pending = VecDeque::from(keys.clone());
    let mut cursor = 0;
    let mut slot = 0;
    let mut dirty = false;
    let mut published = None;
    let mut last = Instant::now();
    let disk = link.upgrade().and_then(|link| {
        Some(Disk::new(
            crate::storage::directory()
                .ok()?
                .join("cache/horizon-stream"),
            link.server(),
            link.dimension(),
        ))
    });
    loop {
        match requests.try_recv() {
            Ok(next) => {
                center = next;
                keys = plan(center);
                pages.retain(|key, _| keys.contains(key));
                pending = VecDeque::from(keys.clone());
                slot = 0;
                dirty = true;
            }
            Err(TryRecvError::Disconnected) => return,
            Err(TryRecvError::Empty) => {}
        }
        let Some(current) = link.upgrade() else {
            return;
        };
        // 首张前取游标，初次铺图期间的改动也能接上。空闲时每次顺带复核一张，补偿通知流水截断。
        if cursor == 0 || pending.is_empty() {
            match current.watch(cursor) {
                Ok((next, regions)) => {
                    cursor = next;
                    if pending.is_empty() {
                        pending.extend(keys.iter().rev().copied().filter(|k| {
                            regions.iter().any(|region| {
                                region.origin().is_ok_and(|[x, z]| k.slot(x, z).is_some())
                            })
                        }));
                        let check = keys[slot];
                        if !pending.contains(&check) {
                            pending.push_back(check);
                        }
                        slot = (slot + 1) % keys.len();
                    }
                }
                Err(_) => {
                    std::thread::sleep(Duration::from_secs(1));
                    continue;
                }
            }
        }
        let key = pending.pop_front().unwrap();
        let old = pages
            .get(&key)
            .map(|page| page.tile.clone())
            .or_else(|| disk.as_ref()?.load(key).map(Arc::new));
        let reply = current.fetch(key, old.clone());
        drop(current);
        let mut pause = Duration::from_millis(25);
        let tile = match reply {
            Ok(Reply::Tile(t) | Reply::Edit(t)) => {
                if let Some(cache) = &disk {
                    let _ = cache.store(&t);
                }
                Some(Arc::new(t))
            }
            Ok(Reply::Current) if !pages.contains_key(&key) => old,
            Ok(Reply::Current) => None,
            Ok(Reply::Wait(ms)) => {
                pause = Duration::from_millis(u64::from(ms).clamp(50, 2000));
                pending.push_front(key);
                None
            }
            Ok(Reply::Unavailable) => {
                if pages.remove(&key).is_some() {
                    dirty = true;
                    if published.take().is_some() && done.send(None).is_err() {
                        return;
                    }
                }
                pause = Duration::from_millis(150);
                None
            }
            Err(_) => {
                pause = Duration::from_secs(1);
                None
            }
        };
        if let Some(tile) = tile {
            pages.insert(key, Page::new(tile, &colors));
            dirty = true;
        }
        if dirty
            && (published != Some(center) || last.elapsed() >= Duration::from_millis(350))
            && keys
                .iter()
                .take_while(|k| k.step == 64)
                .all(|k| pages.contains_key(k))
        {
            if done.send(Some(build(&pages, center))).is_err() {
                return;
            }
            dirty = false;
            published = Some(center);
            last = Instant::now();
        }
        std::thread::sleep(pause);
    }
}
