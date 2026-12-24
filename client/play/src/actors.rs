//! 底座被动生物生命周期：台账由 `mw-mod-actors` 独占，本文件是单机宿主的接线与渲染插值。
//!
//! 生成、移除、位姿、推进、停放与唤醒都经 [`mw_mod_actors::Op`] 执行（见 [`crate::actors_ops`]）；
//! 存档仍是单机 v1 的 `actors`、`actor_names`、`actor_clock` 三个域，由 `encode_group` 写、
//! `decode_group` 读，字节与旧版相同。种类编号以存档里的名称表为准，新登记的种类追加在表尾。
//! 推进按帧区间 `to` 的整数毫秒，台账停放期间不动，恢复活动时 `Resume` 跳过停放的那段时间。
//! 域内推进是串行的，结果与线程数无关。

use crate::actors_ops::{deltas, run};
use crate::actors_reg::build_registry;
use crate::pack::GameplayPack;
use crate::saving::Saving;
use mw_mod_actors::{decode_group, encode_group, ActorEvent, ActorsRead, Op};
use mw_runtime::actors_save::{ACTORS_DOMAIN, ACTOR_CLOCK_DOMAIN, ACTOR_NAMES_DOMAIN};
use mw_runtime::local::Interval;
use mw_runtime::{ActorDelta, ActorPose, ActorRecord, ActorSpec, ChunkPos, Residency, StateStore};
use mw_world::{Coord, WorldEvent};
use std::collections::BTreeMap;
mod on_world_events;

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

fn snapshot_active_poses(state: &mw_mod_actors::ActorsState, out: &mut BTreeMap<u64, ActorPose>) {
    out.clear();
    for rec in state.book().active() {
        out.insert(rec.id, rec.pose);
    }
}

pub(crate) struct ActorsState {
    pub(crate) domain: mw_mod_actors::ActorsState,
    tile_blocks: BTreeMap<String, String>,
    pub(crate) prev_poses: BTreeMap<u64, ActorPose>,
    pub(crate) glides: crate::actor_glide::Glides,
    pending_deltas: Vec<ActorDelta>,
    capture_deltas: bool,
    last_deltas: Vec<ActorDelta>,
    pub(crate) motions: crate::combat_motion::Motions,
    /// 踏上会动的空间的那些，见 `spaces::passengers`。
    pub(crate) crew: mw_passengers::Passengers,
}

/// 读本维度的三个旧域，缺的域交给解码当作没存过。
fn read_group(store: &mut dyn StateStore) -> Result<BTreeMap<&'static str, Vec<u8>>, String> {
    let mut out = BTreeMap::new();
    for name in [ACTORS_DOMAIN, ACTOR_NAMES_DOMAIN, ACTOR_CLOCK_DOMAIN] {
        if let Some(bytes) = store.read_state(name).map_err(|e| e.to_string())? {
            out.insert(name, bytes);
        }
    }
    Ok(out)
}

impl ActorsState {
    pub(crate) fn open(
        seed: i64,
        saving: Option<&Saving>,
        packs: &[Box<dyn GameplayPack>],
        sim_now_ms: u64,
    ) -> Result<Self, String> {
        let built = build_registry(packs)?;
        let kinds: Vec<(&str, ActorSpec)> =
            built.kinds.iter().map(|(n, s)| (n.as_str(), *s)).collect();
        let template = mw_mod_actors::ActorsState::new(seed as u64, &kinds)?;
        let mut domain = template.clone();
        if let Some(s) = saving {
            let loaded = s
                .with_store(|store| read_group(store))
                .and_then(|raw| decode_group(&template, |d| raw.get(d).cloned()));
            match loaded {
                Ok(d) => domain = d,
                Err(e) => eprintln!("存档里的生物状态读不出：{e}"),
            }
        }
        // 旧档或停放过的维度，时钟可能落在当前游戏时刻之前：跳过那段，不补走。
        run(
            &mut domain,
            Op::Resume {
                clock_ms: sim_now_ms,
            },
        )
        .map_err(|e| e.to_string())?;
        let mut prev_poses = BTreeMap::new();
        snapshot_active_poses(&domain, &mut prev_poses);
        Ok(Self {
            domain,
            tile_blocks: built.tile_blocks,
            prev_poses,
            glides: Default::default(),
            pending_deltas: Vec::new(),
            capture_deltas: false,
            last_deltas: Vec::new(),
            motions: Default::default(),
            crew: mw_passengers::Passengers::new(seed as u64),
        })
    }

    pub(crate) fn save(&self, store: &mut dyn StateStore) -> Result<(), String> {
        for (name, bytes) in encode_group(&self.domain) {
            store.write_state(name, &bytes).map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    pub(crate) fn tile_block(&self, kind_name: &str) -> Option<&str> {
        self.tile_blocks.get(kind_name).map(String::as_str)
    }

    pub(crate) fn spawn_passive(&mut self, pos_mm: [Coord; 3], residency: Residency) -> u64 {
        self.spawn_kind(WANDERER_KIND, pos_mm, Some(residency))
            .expect("底座游走者已登记")
    }

    pub(crate) fn spawn_kind(
        &mut self,
        kind: &str,
        pos_mm: [Coord; 3],
        residency: Option<Residency>,
    ) -> Option<u64> {
        let kind = kind.to_owned();
        let op = match residency {
            Some(residency) => Op::SpawnWith {
                kind,
                pos_mm,
                residency,
            },
            None => Op::Spawn { kind, pos_mm },
        };
        let events = self.apply(op).ok()?;
        events.iter().find_map(|e| match e {
            ActorEvent::Spawned { id, .. } => Some(*id),
            _ => None,
        })
    }

    /// 执行一个操作，把事件折进渲染插值与待取增量。
    fn apply(&mut self, op: Op) -> Result<Vec<ActorEvent>, mw_runtime::Reject> {
        let events = run(&mut self.domain, op)?;
        let ds = deltas(&self.domain, &events);
        self.track_lifecycle(&ds);
        self.push_pending(&ds);
        Ok(events)
    }

    pub(crate) fn remove_actor(&mut self, id: u64) -> Option<ActorRecord> {
        let rec = self.record(id)?;
        self.apply(Op::Despawn { id }).ok()?;
        Some(rec)
    }

    pub(crate) fn kill_actor(&mut self, id: u64) -> Option<ActorRecord> {
        let rec = self.record(id)?;
        let kind_name = self.kind_name(rec.kind).map(str::to_owned);
        let spec = self.spec(rec.kind);
        if let (Some(kind_name), Some(spec)) = (kind_name, spec) {
            let seen = crate::combat_motion::death::render_instance(&rec, kind_name, &spec);
            self.motions.mark_dying(id, seen, std::time::Instant::now());
        }
        self.apply(Op::Despawn { id }).ok()?;
        Some(rec)
    }

    pub(crate) fn set_actor_pose(&mut self, id: u64, pose: ActorPose) -> Option<ActorDelta> {
        let events = self.apply(Op::SetPose { id, pose }).ok()?;
        events
            .iter()
            .any(|e| matches!(e, ActorEvent::Moved { .. }))
            .then_some(ActorDelta::Moved { id, pose })
    }

    /// 按固定步长走的生物用这个：台账立刻到位，画面在到下一步之前慢慢跟上。
    pub(crate) fn glide_actor(&mut self, id: u64, pose: ActorPose) -> Option<ActorDelta> {
        let from = self.record(id)?.pose;
        let delta = self.set_actor_pose(id, pose)?;
        self.glides.start(id, from, pose, self.domain.clock_ms());
        Some(delta)
    }

    pub(crate) fn set_actor_next_turn_ms(&mut self, id: u64, next_turn_ms: u64) -> bool {
        self.apply(Op::SetNextTurn { id, next_turn_ms }).is_ok()
    }
}
