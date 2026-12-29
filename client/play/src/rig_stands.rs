//! 世界里哪些机器要画立体造型：位置、朝向、此刻的样子。
//!
//! 按区块记着主格，随世界事件增减；样子和光照近处每台每 200 毫秒查一次，远处每秒一次，错开来查；整块看不见的不查。
//! 动作只在开工时走：每台记自己转了多久，停机就停在那个姿势。这些都只用于画面，不进存档。

use crate::game::VoxelGame;
use glam::Quat;
use mw_scene::voxel::rig::{crowd::Crowd, crowd::Stand, Look, Placed};
use mw_world::{coord, hash_bits, BlockId, BlockPos, Chunk, ChunkPos, Coord, World};
use mw_world::{WorldEvent, CHUNK_SIZE};
use std::collections::{BTreeMap, HashMap};
use std::time::Instant;

#[cfg(feature = "factory")]
mod beat;
mod cranes;
mod decks;
#[cfg(feature = "factory")]
mod gate_tools;
mod kinds;
mod lamps;
#[cfg(feature = "factory")]
mod lines;
mod looks;
mod pistons;
#[cfg(feature = "factory")]
mod rockets;
mod rotors;
#[cfg(feature = "factory")]
mod ships;
mod spectacles;
#[cfg(feature = "factory")]
mod tether;
#[cfg(feature = "factory")]
mod told;
mod voices;
#[cfg(feature = "factory")]
mod wires;

pub(crate) use kinds::hide_blocks;
use kinds::{kinds_of, Kind};

/// 近处的机器隔多少毫秒重新查一次样子和光照。
const LOOK_NEAR_MS: u64 = 200;
/// 动作时间转满这么久归零，免得数字大了以后动作发抖。
const WRAP_MS: u64 = 3_600_000;

#[derive(Clone, Copy)]
struct Spot {
    kind: Kind,
    light: [u8; 2],
    clock: Clock,
}

/// 一台机器的动作走到哪了，以及什么时候重查它的样子。
#[derive(Clone, Copy, Default)]
struct Clock {
    look: Look,
    /// 动作走了多久。
    ran_ms: u64,
    /// 上次取用的时刻，和下次重查的时刻。
    seen_ms: u64,
    due_ms: u64,
}

impl Clock {
    /// 该不该重查；该查时顺便定好下次。
    fn due(&mut self, now_ms: u64, every: u64, id: u64) -> bool {
        if self.due_ms > now_ms {
            return false;
        }
        // 头一次查过之后按位置错开，不挤在同一帧。
        let spread = if self.due_ms == 0 { id % every } else { 0 };
        self.due_ms = now_ms + every - spread;
        true
    }

    /// 走到此刻，只在开工时动。
    fn run(&mut self, now_ms: u64) {
        if self.look == Look::Run && self.seen_ms > 0 {
            self.ran_ms = (self.ran_ms + now_ms.saturating_sub(self.seen_ms)) % WRAP_MS;
        }
        self.seen_ms = now_ms;
    }

    fn seconds(&self) -> f32 {
        self.ran_ms as f32 / 1000.
    }
}

/// 当前维度里有造型的机器。
#[derive(Default)]
pub(crate) struct RigStands {
    /// 头一次收到世界事件时从方块表建好。
    kinds: Option<HashMap<BlockId, Kind>>,
    chunks: BTreeMap<ChunkPos, BTreeMap<BlockPos, Spot>>,
    opened: Option<Instant>,
    /// 出图工具钉住的画面时钟（毫秒），见 [`VoxelGame::hold_picture_clock`]。
    held_ms: Option<u64>,
    moving: spectacles::Moving,
    lamps: lamps::Lamps,
    pistons: pistons::PistonAnims,
    #[cfg(feature = "factory")]
    lines: Option<lines::Lines>,
    #[cfg(feature = "factory")]
    told: told::Told,
}

impl RigStands {
    /// 报告世界的变化。
    fn note(&mut self, world: &World, kinds: &HashMap<BlockId, Kind>, events: &[WorldEvent]) {
        if kinds.is_empty() {
            return;
        }
        for e in events {
            match *e {
                WorldEvent::BlockChanged { pos, old, new } => {
                    if let Some(kind) = kinds.get(&new) {
                        let spots = self.chunks.entry(pos.chunk()).or_default();
                        spots.insert(pos, Spot::new(*kind));
                    } else if kinds.contains_key(&old) {
                        self.forget(pos);
                    }
                }
                WorldEvent::ChunkLoaded(at) => {
                    let Some(chunk) = world.chunk(at) else {
                        continue;
                    };
                    self.scan(at, chunk, kinds);
                }
                WorldEvent::ChunkUnloaded(at) => {
                    self.chunks.remove(&at);
                }
            }
        }
    }

    /// 重数一个区块里的机器，记在 `at` 名下。还在原处的那几台接着原来的动作走。
    fn scan(&mut self, at: ChunkPos, chunk: &Chunk, kinds: &HashMap<BlockId, Kind>) {
        let was = self.chunks.remove(&at).unwrap_or_default();
        if !chunk.present().any(|id| kinds.contains_key(&id)) {
            return;
        }
        let spots = chunk.iter().filter_map(|(p, id)| {
            let cell = |c: Coord, l: u8| c * coord(CHUNK_SIZE) + Coord::from(l);
            let pos = BlockPos::new(cell(at.x, p.x), cell(at.y, p.y), cell(at.z, p.z));
            let kind = *kinds.get(&id)?;
            let same = was.get(&pos).filter(|s| s.kind == kind);
            Some((pos, same.copied().unwrap_or_else(|| Spot::new(kind))))
        });
        self.chunks.insert(at, spots.collect());
    }

    fn forget(&mut self, pos: BlockPos) {
        if let Some(spots) = self.chunks.get_mut(&pos.chunk()) {
            spots.remove(&pos);
            if spots.is_empty() {
                self.chunks.remove(&pos.chunk());
            }
        }
    }

    /// 此刻的机器。`every` 答一个区块里隔多久查一次，不用画的区块答 `None`；`seat` 答占地的角
    /// 摆在哪、怎么转；`probe` 查一台的样子和光照。
    fn stands(
        &mut self,
        now_ms: u64,
        every: impl Fn(ChunkPos) -> Option<u64>,
        seat: impl Fn(BlockPos, &Kind) -> Option<([f64; 3], Quat)>,
        mut probe: impl FnMut(BlockPos, &[[i32; 3]; 2]) -> (Look, [u8; 2]),
        follow: impl Fn(BlockPos, f32, u64) -> Option<u64>,
    ) -> Vec<Stand> {
        let mut out = Vec::new();
        #[cfg(feature = "factory")]
        let mut on_line = std::collections::BTreeSet::new();
        #[cfg(feature = "factory")]
        if let Some(lines) = &mut self.lines {
            let front = [[0, 12, 0], [0, 2, 0]];
            lines.step(now_ms, |pos| probe(pos, &front));
        }
        let spots = self.chunks.iter_mut().filter_map(|(at, spots)| {
            let every = every(*at)?;
            Some(spots.iter_mut().map(move |(pos, spot)| (every, pos, spot)))
        });
        for (every, pos, spot) in spots.flatten() {
            let id = key(*pos);
            if spot.clock.due(now_ms, every, id) {
                (spot.clock.look, spot.light) = probe(*pos, &spot.kind.lit_from);
            }
            spot.clock.run(now_ms);
            // 知道手上那批走到哪的机器，动作跟着批走。
            if spot.clock.look == Look::Run && spot.kind.cycle > 0. {
                if let Some(ran) = follow(*pos, spot.kind.cycle, spot.clock.ran_ms) {
                    spot.clock.ran_ms = ran % WRAP_MS;
                }
            }
            #[cfg(feature = "factory")]
            if let Some(clock) = self.lines.as_ref().and_then(|l| l.clock(*pos)) {
                spot.clock.look = clock.look;
                spot.clock.ran_ms = clock.ran_ms;
                on_line.insert(*pos);
            }
            let Some((at, tilt)) = seat(*pos, &spot.kind) else {
                continue;
            };
            out.push(Stand {
                id,
                rig: spot.kind.rig,
                placed: Placed {
                    at,
                    turns: spot.kind.turns,
                    tilt,
                    look: spot.clock.look,
                    seconds: spot.clock.seconds(),
                    clock: ((now_ms + id % 4096) % WRAP_MS) as f32 / 1000.,
                    light: spot.light,
                },
            });
        }
        #[cfg(feature = "factory")]
        if let Some(lines) = &self.lines {
            out.extend(lines.strips(&on_line));
        }
        out
    }
}

impl Spot {
    fn new(kind: Kind) -> Self {
        Self {
            kind,
            light: [0, 255],
            clock: Clock::default(),
        }
    }
}

/// 位置的稳定编号。
fn key(p: BlockPos) -> u64 {
    let mix = |h: u64, v: Coord| (h ^ u64::from(hash_bits(v))).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    let h = mix(mix(mix(0, p.x), p.y), p.z);
    h ^ (h >> 31)
}

impl VoxelGame {
    /// 出图工具逐帧拍短片时钉住画面时钟：机器动作和带上的货按给的毫秒走，不按墙钟。
    pub fn hold_picture_clock(&mut self, ms: u64) {
        self.dim.rigs.held_ms = Some(ms);
    }

    /// 画面动画走到第几毫秒：钉住时按钉的值，否则从头一次用起算墙钟。
    pub(crate) fn picture_ms(&mut self) -> u64 {
        let rigs = &mut self.dim.rigs;
        rigs.held_ms.unwrap_or_else(|| {
            let opened = rigs.opened.get_or_insert_with(Instant::now);
            opened.elapsed().as_millis() as u64
        })
    }

    /// 画面时钟是否由出图工具钉着。
    #[cfg(feature = "factory")]
    pub(crate) fn picture_clock_held(&self) -> bool {
        self.dim.rigs.held_ms.is_some()
    }

    /// 取出造型表，头一次用到时建好。用完要放回去。
    fn take_kinds(&mut self) -> HashMap<BlockId, Kind> {
        let kinds = self.dim.rigs.kinds.take();
        kinds.unwrap_or_else(|| kinds_of(&self.registry, &self.models))
    }

    /// 报告当前维度这一帧的世界变化。
    pub(crate) fn note_rigs(&mut self, events: &[WorldEvent]) {
        let kinds = self.take_kinds();
        self.dim
            .rigs
            .note(self.dim.streamer.world(), &kinds, events);
        self.dim.rigs.kinds = Some(kinds);
        let now = self.picture_ms();
        let r = &mut self.dim.rigs;
        r.lamps
            .note(&*self.registry, self.dim.streamer.world(), events);
        r.pistons.note(&*self.registry, events, now);
        #[cfg(feature = "factory")]
        self.find_lines(events);
    }

    /// 建材质包里机器造型的形状库；没有造型时为空。建一次要一两秒，返回的活要放到别的线程上做。
    pub fn rig_crowd(&self) -> Option<impl FnOnce() -> Crowd + Send + 'static> {
        if self.models.rigs.is_empty() {
            return None;
        }
        let slots = self.tile_names().into_iter().map(|(i, n)| (n, i)).collect();
        let rigs = self.models.rigs.clone();
        Some(move || rigs.crowd(&slots))
    }
}

#[cfg(test)]
mod tests;
