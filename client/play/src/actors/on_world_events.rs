//! 从 `actors` 拆出：`on_world_events`、`step_frame_in`、`step_ms` 等。

use super::*;

impl ActorsState {
    pub(crate) fn on_world_events(&mut self, events: &[WorldEvent]) {
        self.last_deltas.clear();
        for event in events {
            let op = match *event {
                WorldEvent::ChunkUnloaded(c) => Op::Park {
                    region: runtime_chunk(c),
                },
                WorldEvent::ChunkLoaded(c) => Op::Unpark {
                    region: runtime_chunk(c),
                },
                _ => continue,
            };
            if let Ok(events) = self.apply(op) {
                let ds = deltas(&self.domain, &events);
                self.last_deltas.extend(ds);
            }
        }
    }

    /// 推进到帧区间末，仅推进 `sim` 范围内的活跃生物；范围外保持可见且原地不动。
    pub(crate) fn step_frame_in(
        &mut self,
        time: Interval,
        sim: Option<&mw_world::sim_range::SimRange>,
    ) {
        let _ = self.apply(Op::Resume {
            clock_ms: time.from,
        });
        let ds = self.advance_to(time.to, sim);
        self.last_deltas.extend(ds);
    }

    pub(crate) fn step_ms(&mut self, dt_ms: u64) -> Vec<ActorDelta> {
        if dt_ms == 0 {
            return Vec::new();
        }
        let until = self.domain.clock_ms().saturating_add(dt_ms);
        self.advance_to(until, None)
    }

    pub(super) fn advance_to(
        &mut self,
        until_ms: u64,
        sim: Option<&mw_world::sim_range::SimRange>,
    ) -> Vec<ActorDelta> {
        if until_ms <= self.domain.clock_ms() {
            return Vec::new();
        }
        snapshot_active_poses(&self.domain, &mut self.prev_poses);
        self.glides.settle(until_ms);
        // 活跃个体都视作已加载，区块的装卸由世界事件经停放与唤醒表达。
        let loaded = crate::actors_ops::collect_regions(&self.domain, None);
        let sim_regions =
            sim.map(|range| crate::actors_ops::collect_regions(&self.domain, Some(range)));
        match self.apply(Op::Advance {
            until_ms,
            loaded_regions: loaded,
            sim_regions,
        }) {
            Ok(events) => deltas(&self.domain, &events),
            Err(_) => Vec::new(),
        }
    }

    pub(crate) fn last_deltas(&self) -> &[ActorDelta] {
        &self.last_deltas
    }

    /// 开关待取增量的累积；默认关闭，由联机同步等消费方显式开启。关闭时丢弃已积的增量。
    pub(crate) fn set_capture_deltas(&mut self, on: bool) {
        self.capture_deltas = on;
        if !on {
            self.pending_deltas.clear();
        }
    }

    pub(super) fn push_pending(&mut self, deltas: &[ActorDelta]) {
        if self.capture_deltas {
            self.pending_deltas.extend_from_slice(deltas);
        }
    }

    pub(crate) fn drain_pending(&mut self) -> Vec<ActorDelta> {
        std::mem::take(&mut self.pending_deltas)
    }

    pub(super) fn track_lifecycle(&mut self, deltas: &[ActorDelta]) {
        for delta in deltas {
            match *delta {
                ActorDelta::Spawned(rec) => {
                    self.prev_poses.insert(rec.id, rec.pose);
                }
                ActorDelta::Removed { id } => {
                    self.prev_poses.remove(&id);
                }
                ActorDelta::Moved { .. } => {}
            }
        }
    }
}
