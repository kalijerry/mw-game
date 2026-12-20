//! 底座被动生物生命周期：独立于工厂与战斗玩法包的台账、插值与射线检测。

use crate::actors_reg::build_registry;
use crate::actors_save::{load_from_store, save_to_store};
use crate::pack::GameplayPack;
use crate::saving::Saving;
use mw_mod_actors::{ActorEvent, ActorsRead, ActorsState as DomainState, Op};
use mw_runtime::local::Interval;
use mw_runtime::{
    ActorBook, ActorDelta, ActorPose, ActorRecord, ActorSpec, ChunkPos, Handle, NameTable, Par,
    Registry, Reject, Residency, StateStore, ACTOR_KIND,
};
use mw_world::WorldEvent;
use std::collections::BTreeMap;

/// 底座内置的最简被动游走生物种类名称。
pub const WANDERER_KIND: &str = "base:wanderer";
/// 底座内置最简被动生物的默认渲染方块。
pub const WANDERER_TILE_BLOCK: &str = "base:clay";
/// 底座内置最简被动生物的占位与移动规格。
pub const WANDERER_SPEC: ActorSpec = ActorSpec {
    half_width_mm: 350,
    height_mm: 1_200,
    speed_mm_s: 1_400,
    residency: Residency::Persistent,
};

fn runtime_chunk(c: mw_world::ChunkPos) -> ChunkPos {
    ChunkPos {
        x: c.x,
        y: c.y,
        z: c.z,
    }
}

fn snapshot_active_poses(book: &ActorBook, out: &mut BTreeMap<u64, ActorPose>) {
    out.clear();
    for rec in book.active() {
        out.insert(rec.id, rec.pose);
    }
}

/// 单机生物状态：台账、时钟与规格归生物域 `base:actors`，所有写入走域的操作；
/// 本结构另管渲染插值、增量累积与种类的渲染方块。
pub(crate) struct ActorsState {
    pub(crate) registry: Registry,
    pub(crate) dom: DomainState,
    tile_blocks: BTreeMap<String, String>,
    pub(crate) prev_poses: BTreeMap<u64, ActorPose>,
    pending_deltas: Vec<ActorDelta>,
    capture_deltas: bool,
    last_deltas: Vec<ActorDelta>,
}

impl ActorsState {
    pub(crate) fn open(
        seed: i64,
        saving: Option<&Saving>,
        packs: &[Box<dyn GameplayPack>],
        sim_now_ms: u64,
    ) -> Result<Self, String> {
        let built = build_registry(packs)?;
        let (registry, specs, tile_blocks) = (built.registry, built.specs, built.tile_blocks);
        let table = registry
            .names(ACTOR_KIND)
            .ok_or_else(|| "缺少生物种类名称表".to_owned())?;
        let mut kinds = Vec::new();
        for name in table.names() {
            let handle = table
                .handle(name)
                .ok_or_else(|| format!("缺少生物种类 {name}"))?;
            let spec = specs
                .get(&handle)
                .ok_or_else(|| format!("缺少生物种类规格 {name}"))?;
            kinds.push((name.as_str(), *spec));
        }
        let mut dom = DomainState::new(seed as u64, &kinds)?;
        if let Some(s) = saving {
            match s.with_store(|store| load_from_store(store, &registry)) {
                Ok((book, clock)) => dom = dom.with_book(book, clock)?,
                Err(e) => eprintln!("存档里的生物状态读不出：{e}"),
            }
        }
        dom.skip_clock_to(sim_now_ms);
        let mut prev_poses = BTreeMap::new();
        snapshot_active_poses(dom.book(), &mut prev_poses);
        Ok(Self {
            registry,
            dom,
            tile_blocks,
            prev_poses,
            pending_deltas: Vec::new(),
            capture_deltas: false,
            last_deltas: Vec::new(),
        })
    }

    pub(crate) fn save(&self, store: &mut dyn StateStore) -> Result<(), String> {
        save_to_store(store, &self.registry, self.dom.book(), self.dom.clock_ms())
    }

    pub(crate) fn tile_block(&self, kind_name: &str) -> Option<&str> {
        self.tile_blocks.get(kind_name).map(String::as_str)
    }

    /// 经域提交一个操作，返回对应的增量；被拒绝时状态不变。
    fn run(&mut self, op: Op, par: Par<'_>) -> Result<Vec<ActorDelta>, Reject> {
        let events = self.dom.run_local(&op, par)?;
        let book = self.dom.book();
        Ok(events
            .iter()
            .filter_map(|e| match *e {
                ActorEvent::Spawned { id, .. } => book.get(id).map(|r| ActorDelta::Spawned(*r)),
                ActorEvent::Moved { id, .. } => {
                    book.get(id).map(|r| ActorDelta::Moved { id, pose: r.pose })
                }
                ActorEvent::Removed { id } => Some(ActorDelta::Removed { id }),
            })
            .collect())
    }

    pub(crate) fn spawn_passive(&mut self, pos_mm: [i32; 3], residency: Residency) -> u64 {
        self.spawn_named(WANDERER_KIND, pos_mm, Some(residency))
            .expect("底座生物种类已登记")
    }

    pub(crate) fn spawn_kind(
        &mut self,
        kind: &str,
        pos_mm: [i32; 3],
        residency: Option<Residency>,
    ) -> Option<u64> {
        self.spawn_named(kind, pos_mm, residency)
    }

    fn spawn_named(
        &mut self,
        kind: &str,
        pos_mm: [i32; 3],
        residency: Option<Residency>,
    ) -> Option<u64> {
        let op = Op::Spawn {
            kind: kind.to_owned(),
            pos_mm,
            residency,
        };
        let deltas = self.run(op, Par::serial()).ok()?;
        let Some(ActorDelta::Spawned(rec)) = deltas.first().copied() else {
            return None;
        };
        self.prev_poses.insert(rec.id, rec.pose);
        self.push_pending(&deltas);
        Some(rec.id)
    }

    pub(crate) fn remove_actor(&mut self, id: u64) -> Option<ActorRecord> {
        let rec = self.record(id)?;
        let deltas = self.run(Op::Despawn { id }, Par::serial()).ok()?;
        self.prev_poses.remove(&id);
        self.push_pending(&deltas);
        Some(rec)
    }

    pub(crate) fn set_actor_pose(&mut self, id: u64, pose: ActorPose) -> Option<ActorDelta> {
        let deltas = self.run(Op::SetPose { id, pose }, Par::serial()).ok()?;
        self.push_pending(&deltas);
        deltas.first().copied()
    }

    pub(crate) fn set_actor_next_turn_ms(&mut self, id: u64, next_turn_ms: u64) -> bool {
        self.run(Op::SetNextTurn { id, next_turn_ms }, Par::serial())
            .is_ok()
    }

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
            let Ok(deltas) = self.run(op, Par::serial()) else {
                continue;
            };
            self.track_lifecycle(&deltas);
            self.last_deltas.extend_from_slice(&deltas);
            self.push_pending(&deltas);
        }
    }

    pub(crate) fn step_frame(&mut self, time: Interval, par: Par<'_>) {
        // 旧档或单独步进过的生物可能已经走到帧末之后，不能重放已处理的时间。
        self.dom.skip_clock_to(time.from);
        let deltas = self.step_ms(time.to.saturating_sub(self.dom.clock_ms()), par);
        self.last_deltas.extend_from_slice(&deltas);
    }

    pub(crate) fn step_ms(&mut self, dt_ms: u64, par: Par<'_>) -> Vec<ActorDelta> {
        if dt_ms == 0 {
            return Vec::new();
        }
        snapshot_active_poses(self.dom.book(), &mut self.prev_poses);
        let until_ms = self.dom.clock_ms().saturating_add(dt_ms);
        let deltas = self.run(Op::Step { until_ms }, par).unwrap_or_default();
        self.push_pending(&deltas);
        deltas
    }

    pub(crate) fn record(&self, id: u64) -> Option<ActorRecord> {
        self.dom.book().get(id).copied()
    }
    pub(crate) fn active_len(&self) -> usize {
        self.dom.book().len()
    }
    pub(crate) fn parked_len(&self) -> usize {
        self.dom.book().parked_len()
    }
    pub(crate) fn active_iter(&self) -> impl Iterator<Item = &ActorRecord> {
        self.dom.book().active()
    }
    pub(crate) fn parked_iter(&self) -> impl Iterator<Item = &ActorRecord> {
        self.dom.book().parked()
    }
    pub(crate) fn in_chunk(&self, chunk: ChunkPos) -> Vec<&ActorRecord> {
        self.dom.book().in_chunk(chunk)
    }
    pub(crate) fn spec(&self, kind: Handle) -> Option<ActorSpec> {
        self.dom.specs().get(&kind).copied()
    }
    pub(crate) fn kind_name(&self, handle: Handle) -> Option<&str> {
        self.registry.names(ACTOR_KIND)?.name(handle)
    }
    pub(crate) fn kind_table(&self) -> &NameTable {
        self.registry
            .names(ACTOR_KIND)
            .expect("actor kind table registered")
    }
    pub(crate) fn last_deltas(&self) -> &[ActorDelta] {
        &self.last_deltas
    }
    pub(crate) fn sim_ms(&self) -> u64 {
        self.dom.clock_ms()
    }
    /// 开关待取增量的累积；默认关闭，由联机同步等消费方显式开启。关闭时丢弃已积的增量。
    pub(crate) fn set_capture_deltas(&mut self, on: bool) {
        self.capture_deltas = on;
        if !on {
            self.pending_deltas.clear();
        }
    }
    fn push_pending(&mut self, deltas: &[ActorDelta]) {
        if self.capture_deltas {
            self.pending_deltas.extend_from_slice(deltas);
        }
    }
    pub(crate) fn drain_pending(&mut self) -> Vec<ActorDelta> {
        std::mem::take(&mut self.pending_deltas)
    }

    fn track_lifecycle(&mut self, deltas: &[ActorDelta]) {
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
