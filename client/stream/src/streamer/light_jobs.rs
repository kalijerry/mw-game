//! 流式加载的光照任务：近处和视野内先算，同一列自上而下；填满的和开阔天空的区块当场写好，
//! 其余交给后台，写区 L∞ ≤ 2 互斥并限制在途数。

use super::budget::Budget;
use super::depth::Kind;
use super::jobs::{neighbours, track, SNAPSHOT_BUDGET};
use super::light_order::LightOrder;
use super::*;
use std::cmp::Reverse;

use mw_coord::{delta, Coord};
use mw_world::PlainLight;

#[cfg(test)]
mod tests;

/// 只提示先查哪一块，不缓存就绪结论。用完整坐标核对，撞槽只会丢掉旧提示。
/// 每个流固定 2048 个槽，阻塞位置距中心每轴最多两块，只存相对偏移。
const SLOTS: usize = 2048;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Check {
    Neighbour,
    Sky,
}

#[derive(Clone, Copy)]
struct Hint {
    pos: ChunkPos,
    check: Check,
    offset: [i8; 3],
}

pub(super) struct LightHints(Box<[Option<Hint>]>);

impl Default for LightHints {
    fn default() -> Self {
        Self(vec![None; SLOTS].into_boxed_slice())
    }
}

impl LightHints {
    fn slot(p: ChunkPos) -> usize {
        let x = (p.x as usize).wrapping_mul(73);
        let y = (p.y as usize).wrapping_mul(269);
        (x ^ y ^ p.z as usize) % SLOTS
    }

    fn get(&self, p: ChunkPos, check: Check) -> Option<ChunkPos> {
        let h = self.0[Self::slot(p)]?;
        (h.pos == p && h.check == check).then(|| p.offset(h.offset.map(i32::from)))
    }

    fn remember(&mut self, pos: ChunkPos, check: Check, n: ChunkPos) {
        let offset = [n.x - pos.x, n.y - pos.y, n.z - pos.z].map(|d| d as i8);
        self.0[Self::slot(pos)] = Some(Hint { pos, check, offset });
    }
}

/// 一帧里至少看多少个暂时还不能算的区块。加载时等邻居的可能有几千个，逐个检查比算还贵。
pub(super) const MIN_MISSES: usize = 192;
/// 看够 [`MIN_MISSES`] 个之后，这段时间还没用完就接着看。
pub(super) const MISS_BUDGET: Duration = Duration::from_micros(500);

impl ChunkStreamer {
    pub(super) fn apply_light(&mut self, pos: ChunkPos, serial: u64, region: Box<RegionLight>) {
        self.bump_busy(pos, false);
        if self.lighting.get(&pos) != Some(&serial) {
            return;
        }
        self.lighting.remove(&pos);
        self.groups.lit(pos);
        // 粗网格可能越过第一层到粗格内部取光，估光网格也不能用旧精确值作基线。
        let wide = |p| {
            self.estimated_mesh.contains(&p) || self.mesh_step.get(&p).is_some_and(|&step| step > 1)
        };
        let changed = mw_world::light::apply_region_with_mesh(
            &mut self.world,
            &*self.registry,
            pos,
            *region,
            wide,
        );
        for changed in changed {
            self.groups.lit(changed);
            if !self.draws(changed) && !self.waiting_to_upload(changed) {
                self.diag.mark(changed, StreamChunkStage::WaitMesh);
            }
        }
    }

    /// 光照任务以 `pos` 为中心，会改写 3×3×3 区块，网格采样还会读外扩 1 圈，
    /// 因此 5×5×5 范围内的网格都要等它完成。
    pub(super) fn bump_busy(&mut self, pos: ChunkPos, up: bool) {
        self.light_busy.update(pos, up);
    }

    /// 两个光照任务各自的写入范围都是 3×3×3，中心距 `L∞ ≤ 2` 时写入范围可能重叠。
    fn light_conflicts(&self, pos: ChunkPos) -> bool {
        self.lighting.keys().any(|&q| {
            (pos.x - q.x)
                .abs()
                .max((pos.y - q.y).abs())
                .max((pos.z - q.z).abs())
                <= 2
        })
    }

    /// 光照在途上限。结果每帧只收一次，在途数要比工作线程多，线程才不会空等下一帧。
    fn max_lighting(&self) -> usize {
        let threads = self.cfg.threads;
        self.depth
            .limit(Kind::Light, threads, (threads * 2).clamp(2, 32))
    }

    /// 光照先后：编辑过的先算；其余水平距离近的先算，身后的按两倍距离排；
    /// 同一列自上而下，天光一次传到底。
    fn light_order(&self, p: ChunkPos) -> (bool, i64, Reverse<Coord>, ChunkPos) {
        let (dx, dz) = (delta(p.x, self.center.x), delta(p.z, self.center.z));
        let dist = i64::from(dx).pow(2) + i64::from(dz).pow(2);
        let ahead = dx as f32 * self.facing[0] + dz as f32 * self.facing[1];
        let weight = if ahead < 0. { 4 } else { 1 };
        let loading = !self.world.light_settled(p);
        (loading, dist.saturating_mul(weight), Reverse(p.y), p)
    }

    /// 和 neighbours_present 一样，宿主送块时不等邻居。视距、观察点和票都可能已变。
    fn missing_light_neighbour(&mut self, p: ChunkPos) -> bool {
        if self.source.deferred() {
            return false;
        }
        let missing = |n| !self.world.is_loaded(n) && self.within(n, 0);
        if self
            .light_hints
            .get(p, Check::Neighbour)
            .is_some_and(missing)
        {
            return true;
        }
        let Some(n) = neighbours(p).find(|&n| missing(n)) else {
            return false;
        };
        self.light_hints.remember(p, Check::Neighbour, n);
        true
    }

    /// 新放入的区块要等上方两层先算好：计算范围的顶面从那里取天光，提前算只会得到一片黑，
    /// 之后还要重来。编辑引起的重算不等，立即进行。
    fn waits_for_sky(&mut self, p: ChunkPos) -> bool {
        if self.world.light_settled(p) {
            return false;
        }
        let dark = |n| !self.world.light_settled(n) && self.world.is_loaded(n);
        if self.light_hints.get(p, Check::Sky).is_some_and(dark) {
            return true;
        }
        for dy in 1..=2 {
            for i in 0..9 {
                let n = ChunkPos::new(p.x + i % 3 - 1, p.y + dy, p.z + i / 3 - 1);
                if dark(n) {
                    self.light_hints.remember(p, Check::Sky, n);
                    return true;
                }
            }
        }
        false
    }

    /// 告诉调度玩家的水平朝向 `[x, z]`，视野内的光照先算。全零表示不分前后。
    pub fn set_facing(&mut self, facing: [f32; 2]) {
        self.facing = facing;
    }

    fn park_hint(&mut self, pos: ChunkPos, check: Check) -> usize {
        if !self.waiting_light.wakeups {
            return 0;
        }
        match self.light_hints.get(pos, check) {
            Some(n) => self.waiting_light.park(pos, n, check == Check::Sky),
            None => 0,
        }
    }

    pub(super) fn request_light(&mut self) {
        self.waiting_light.extend(self.world.take_light_dirty());
        self.waiting_light.retry();
        if self.waiting_light.ready.is_empty() || self.lighting.len() >= self.max_lighting() {
            return;
        }
        let cursor = std::mem::take(&mut self.light_resume);
        self.waiting_light.work.ranked += self.waiting_light.ready.len() as u64;
        let ready = self.waiting_light.ready.keys().copied();
        let order = LightOrder::new(ready, cursor, |p| self.light_order(p));
        let mut parked = 0;
        let max_lighting = self.max_lighting();
        let (base, threads) = (self.cfg.max_snapshots, self.cfg.threads);
        let mut budget = (self.depth).batch(base, threads, max_lighting, self.lighting.len());
        let (mut handled, mut misses) = (0, 0);
        let time = Budget::new(self.depth.time_per_frame(SNAPSHOT_BUDGET));
        let scan = Budget::new(self.depth.time_per_frame(MISS_BUDGET));
        let (edited, resume) = (order.edited, order.resume);
        let mut batch: Vec<crate::pool::Job> = Vec::new();
        for (i, pos) in order.turn() {
            if !self.world.is_loaded(pos) {
                self.waiting_light.remove(&pos);
                continue;
            }
            // 收集 5×5×5 区块的快照较重，一帧最多花这么久，剩下的下一帧再交。
            let full = self.lighting.len() >= max_lighting || budget == 0;
            if full || (handled > 0 && time.spent()) {
                if i < edited {
                    // 还没轮到加载中的，下一帧仍从原处接着看。
                    self.light_resume = resume;
                }
                break;
            }
            if misses >= MIN_MISSES && scan.spent() {
                self.light_resume = i.saturating_sub(parked);
                break;
            }
            self.waiting_light.work.scanned += 1;
            if self.light_conflicts(pos) {
                misses += 1;
                continue;
            }
            if self.missing_light_neighbour(pos) {
                parked += self.park_hint(pos, Check::Neighbour);
                misses += 1;
                continue;
            }
            // 只有真正写好或交出去的才算进度；等上方光照的不算，否则时间用完会一直停在它们身上。
            match self.world.settle_plain_light(pos, &*self.registry) {
                PlainLight::Settled => {
                    self.groups.lit(pos);
                    // 已完成的网格可能没有可见面。单独补光不会派发网格任务，
                    // 只有首次建网格需要在这里开始计时，后续重建在派工时打点。
                    if self.diag.enabled()
                        && !self.is_chunk_meshed(pos)
                        && !self.waiting_to_upload(pos)
                    {
                        if self.world.chunk(pos).is_some_and(|c| c.is_empty())
                            || !self.needs_mesh(pos)
                        {
                            self.diag.mark(pos, StreamChunkStage::Shown);
                        } else if !self.live.contains(&pos) {
                            self.diag.mark(pos, StreamChunkStage::WaitMesh);
                        }
                    }
                    handled += 1;
                    self.waiting_light.ready.remove(&pos);
                    self.waiting_light.lit(pos);
                    continue;
                }
                PlainLight::Waiting => {
                    parked += self.waiting_light.park(pos, pos.offset([0, 1, 0]), true);
                    misses += 1;
                    continue;
                }
                PlainLight::No if self.waits_for_sky(pos) => {
                    parked += self.park_hint(pos, Check::Sky);
                    misses += 1;
                    continue;
                }
                PlainLight::No => {}
            }
            handled += 1;
            budget -= 1;
            self.waiting_light.ready.remove(&pos);
            self.serial += 1;
            let serial = self.serial;
            self.lighting.insert(pos, serial);
            self.bump_busy(pos, true);
            let snapshot = self.world.snapshot_light(pos);
            let (registry, tx, ns) = (
                Arc::clone(&self.registry),
                self.tx.clone(),
                Arc::clone(&self.worker_ns),
            );
            batch.push(Box::new(move || {
                mw_trace::zone!("区块.光照");
                let t = Instant::now();
                let region = Box::new(snapshot.compute(&*registry));
                track(&ns, 1, t);
                let _ = tx.send(Msg::Lit {
                    pos,
                    serial,
                    region,
                });
            }));
        }
        self.pool
            .submit_boxed_batch(crate::pool::Priority::Urgent, batch);
    }
}
