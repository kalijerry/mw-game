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
    pub fn start(terrain: FarTerrain, colors: Arc<BlockColors>, at: Point) -> Option<Self> {
        let (ask, asked) = sync_channel::<(Point, Arc<AtomicBool>)>(1);
        let (done, ready) = sync_channel(1);
        std::thread::Builder::new()
            .name("horizon-outer".into())
            .spawn(move || {
                let mut sampler = RingSampler::default();
                while let Ok((center, cancel)) = asked.recv() {
                    let expired = || cancel.load(Ordering::Relaxed);
                    let rings = sampler.sample(center, expired, |x, z| {
                        let (y, block) = terrain.column(x, z);
                        let water = block.ends_with("water");
                        if water {
                            return (y as f32 + 0.7, None);
                        }
                        let color = {
                            let base = colors.of(block);
                            if let Some((_, leaves)) = terrain.far_tree(x - 2, z - 2, 4) {
                                let canopy = colors.of(leaves);
                                std::array::from_fn(|i| {
                                    ((u16::from(base[i]) + u16::from(canopy[i]) * 2) / 3) as u8
                                })
                            } else {
                                base
                            }
                        };
                        (y as f32 + 1., Some(color))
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
