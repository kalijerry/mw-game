//! 外层地平线独立取样。后台一次只计算一个中心，移动时丢掉过期请求。
use super::{BlockColors, FarTerrain};
use mw_horizon::{ring_center, RingSampler, Rings};
use mw_world::Coord;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::sync::Arc;

type Point = [Coord; 2];

pub(super) struct Outer {
    ask: SyncSender<(Point, Arc<AtomicBool>)>,
    ready: Receiver<Option<Rings>>,
    active: Option<(Point, Arc<AtomicBool>)>,
    wanted: Point,
    loaded: Option<Point>,
}

impl Outer {
    pub fn start(terrain: Arc<FarTerrain>, colors: Arc<BlockColors>, at: Point) -> Option<Self> {
        let (ask, asked) = sync_channel::<(Point, Arc<AtomicBool>)>(1);
        let (done, ready) = sync_channel(1);
        std::thread::Builder::new()
            .name("horizon-outer".into())
            .spawn(move || {
                let mut sampler = RingSampler::default();
                while let Ok((center, cancel)) = asked.recv() {
                    let expired = || cancel.load(Ordering::Relaxed);
                    let rings = sampler.sample_tiered(center, expired, |x, z, step| {
                        if step >= 128 {
                            if let Some(s) = terrain.land_sample(x, z, step) {
                                if s.water {
                                    return (s.level as f32 + 0.7, None);
                                }
                                return (s.level as f32 + 1., Some(colors.of(s.cover)));
                            }
                        }
                        outer_column(&terrain, &colors, x, z)
                    });
                    if done.send(rings).is_err() {
                        break;
                    }
                }
            })
            .ok()?;
        Some(Self {
            ask,
            ready,
            active: None,
            wanted: ring_center(at),
            loaded: None,
        })
    }

    /// 始终只有一份在途。每次请求都有完成或取消回执，只在离屏验收等待。
    pub fn update(&mut self, at: Point, wait: bool) -> Option<Rings> {
        if moved(at, self.wanted, 704) {
            self.wanted = ring_center(at);
        }
        loop {
            if self.active.is_none() {
                if self.loaded == Some(self.wanted) {
                    return None;
                }
                let cancel = Arc::new(AtomicBool::new(false));
                self.ask.try_send((self.wanted, cancel.clone())).ok()?;
                self.active = Some((self.wanted, cancel));
            }
            let (center, cancel) = self.active.as_ref()?;
            if *center != self.wanted {
                cancel.store(true, Ordering::Relaxed);
            }
            let result = if wait {
                self.ready.recv().ok()?
            } else {
                self.ready.try_recv().ok()?
            };
            let (center, _) = self.active.take()?;
            if center == self.wanted && result.is_some() {
                self.loaded = Some(center);
                return result;
            }
        }
    }

    pub fn covers(&self, at: Point) -> bool {
        self.loaded.is_some_and(|c| !moved(at, c, 959))
    }
}

fn outer_column(
    terrain: &FarTerrain,
    colors: &BlockColors,
    x: Coord,
    z: Coord,
) -> (f32, Option<[u8; 3]>) {
    let (y, block) = terrain.column(x, z);
    if block.ends_with("water") {
        return (y as f32 + 0.7, None);
    }
    let floor = y as f32 + 1.;
    let base = colors.of(block);
    let Some((tree, leaves)) = terrain.far_tree(x - 2, z - 2, 4) else {
        return (floor, Some(base));
    };

    // 先命中树冠才复查一处。偏移锁在世界坐标上，三层采样共用。
    let canopy = colors.of(leaves).map(u16::from);
    // 单株只给出林缘地色；多点命中才抬高整片林冠，并限制上沿的起伏。
    let (lift, cover, canopy) = match terrain.far_tree(x + 10, z - 10, 4) {
        Some((neighbor, leaves)) => {
            let other = colors.of(leaves);
            let average = std::array::from_fn(|i| (canopy[i] + u16::from(other[i])) / 2);
            let lift = ((tree.rise + neighbor.rise) as f32 * 0.5).min(14.) * 0.55;
            (lift, 15, average)
        }
        None => (0., 7, canopy),
    };
    let color = std::array::from_fn(|i| {
        let ground = u16::from(base[i]) * (20 - cover);
        ((ground + canopy[i] * cover) / 20) as u8
    });
    (floor + lift, Some(color))
}

fn moved(at: Point, center: Point, limit: u64) -> bool {
    (0..2).any(|i| at[i].abs_diff(center[i]) > limit)
}

impl Drop for Outer {
    fn drop(&mut self) {
        if let Some((_, cancel)) = &self.active {
            cancel.store(true, Ordering::Relaxed);
        }
    }
}
