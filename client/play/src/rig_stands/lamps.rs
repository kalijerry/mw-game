//! 以已经同步的电路灯外观控制相邻灯头。只在方块变化时查邻格，切维度随造型表切换。

use crate::VoxelGame;
use glam::DVec3;
use mw_circuit::{Look, Piece, Tone};
use mw_packs::lamps::{Facing, Fixture, LampControl};
use mw_world::{
    BlockAccess, BlockId, BlockPos, BlockRegistry, ChunkPos, Coord, Face, World, WorldEvent,
};
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};

struct Kinds {
    flood: Option<BlockId>,
    ceiling: Option<BlockId>,
    inputs: Vec<(BlockId, Piece)>,
}

impl Kinds {
    fn new(registry: &dyn BlockRegistry) -> Self {
        let inputs = [
            Piece::Lamp(Look::Off),
            Piece::Lamp(Look::On),
            Piece::Lamp(Look::Busy),
            Piece::Indicator(Tone::Green),
            Piece::Indicator(Tone::Yellow),
            Piece::Indicator(Tone::Red),
        ]
        .into_iter()
        .filter_map(|p| Some((registry.lookup(&p.name())?, p)))
        .collect();
        Self {
            flood: registry.lookup("base:floodlight"),
            ceiling: registry.lookup("base:ceiling_lamp"),
            inputs,
        }
    }

    fn fixture(&self, id: BlockId) -> bool {
        Some(id) == self.flood || Some(id) == self.ceiling
    }

    fn input(&self, id: BlockId) -> Option<Piece> {
        self.inputs.iter().find(|p| p.0 == id).map(|p| p.1)
    }

    fn read(&self, world: &World, pos: BlockPos) -> Option<Fixture> {
        let id = world.block(pos)?;
        if !self.fixture(id) {
            return None;
        }
        // 下方灯座优先，其余按固定面序。只选一个，避免相邻两盏灯重复投光。
        let sides = [
            Face::NegY,
            Face::PosY,
            Face::NegX,
            Face::PosX,
            Face::NegZ,
            Face::PosZ,
        ];
        sides.into_iter().find_map(|side| {
            let input = self.input(world.block(pos.neighbor(side))?)?;
            let fixture = match input {
                Piece::Lamp(_) if Some(id) == self.ceiling => Fixture::Ceiling,
                Piece::Lamp(_) => match side {
                    Face::NegY => Fixture::Rotating,
                    Face::PosY => Fixture::Fixed(Facing::Down),
                    Face::PosX => Fixture::Fixed(Facing::West),
                    Face::NegX => Fixture::Fixed(Facing::East),
                    Face::PosZ => Fixture::Fixed(Facing::North),
                    Face::NegZ => Fixture::Fixed(Facing::South),
                },
                Piece::Indicator(tone) if Some(id) == self.flood => Fixture::Warning {
                    red: tone == Tone::Red,
                },
                _ => return None,
            };
            LampControl {
                fixture,
                enabled: true,
                signal: Some(matches!(
                    input,
                    Piece::Lamp(Look::On) | Piece::Indicator(Tone::Red | Tone::Yellow)
                )),
                invert: false,
            }
            .requested()
        })
    }
}

#[derive(Default)]
struct Group {
    mounts: BTreeSet<BlockPos>,
    lit: BTreeMap<BlockPos, Fixture>,
}

struct Selection {
    center: ChunkPos,
    top: Option<Coord>,
    lights: Vec<(BlockPos, Fixture)>,
}

#[derive(Default)]
pub(super) struct Lamps {
    kinds: Option<Kinds>,
    chunks: BTreeMap<ChunkPos, Group>,
    selected: Cell<Option<Selection>>,
}

impl Lamps {
    pub(super) fn note(
        &mut self,
        registry: &dyn BlockRegistry,
        world: &World,
        events: &[WorldEvent],
    ) {
        let kinds = self.kinds.get_or_insert_with(|| Kinds::new(registry));
        if kinds.ceiling.is_none() && kinds.flood.is_none() {
            return;
        }
        let mut dirty = BTreeSet::new();
        for event in events {
            match *event {
                WorldEvent::BlockChanged { pos, old, new } => {
                    let at = pos.chunk();
                    if kinds.fixture(new) {
                        self.chunks.entry(at).or_default().mounts.insert(pos);
                        dirty.insert(at);
                    } else if kinds.fixture(old) {
                        if let Some(group) = self.chunks.get_mut(&at) {
                            group.mounts.remove(&pos);
                            if group.mounts.is_empty() {
                                self.chunks.remove(&at);
                            }
                            dirty.insert(at);
                        }
                    }
                    if kinds.input(old).is_some() || kinds.input(new).is_some() {
                        for face in Face::ALL {
                            let neighbor = pos.neighbor(face).chunk();
                            if self.chunks.contains_key(&neighbor) {
                                dirty.insert(neighbor);
                            }
                        }
                    }
                }
                WorldEvent::ChunkLoaded(at) | WorldEvent::ChunkUnloaded(at) => {
                    if self.chunks.remove(&at).is_some() {
                        dirty.insert(at);
                    }
                    if let Some(chunk) = world.chunk(at) {
                        if chunk.present().any(|id| kinds.fixture(id)) {
                            let origin = at.origin();
                            let group = self.chunks.entry(at).or_default();
                            for (p, _) in chunk.iter().filter(|(_, id)| kinds.fixture(*id)) {
                                group
                                    .mounts
                                    .insert(origin.offset([p.x, p.y, p.z].map(i32::from)));
                            }
                            dirty.insert(at);
                        }
                    }
                    if !self.chunks.is_empty() {
                        for face in Face::ALL {
                            let neighbor = at.neighbor(face);
                            if self.chunks.contains_key(&neighbor) {
                                dirty.insert(neighbor);
                            }
                        }
                    }
                }
            }
        }
        if !dirty.is_empty() {
            self.selected.set(None);
        }
        for at in dirty {
            if let Some(group) = self.chunks.get_mut(&at) {
                group.lit = group
                    .mounts
                    .iter()
                    .filter_map(|&pos| Some((pos, kinds.read(world, pos)?)))
                    .collect();
            }
        }
    }

    // 移动相机只在跨区块时重新选灯。只缓存位置和光学设置，动画仍按本帧游戏时间求值。
    fn select(&self, center: ChunkPos, top: Option<Coord>) -> Selection {
        if let Some(last) = self.selected.take() {
            if last.center == center && last.top == top {
                return last;
            }
        }
        let mut near: Vec<_> = self
            .chunks
            .iter()
            .filter(|(k, g)| !g.lit.is_empty() && k.dist_sq(center) <= 49)
            .collect();
        near.sort_unstable_by_key(|(k, _)| (k.dist_sq(center), **k));
        let lights = near
            .into_iter()
            .flat_map(|(_, group)| &group.lit)
            .filter(|(p, _)| top.is_none_or(|t| p.y <= t))
            .take(128)
            .map(|(&p, &lens)| (p, lens))
            .collect();
        Selection {
            center,
            top,
            lights,
        }
    }
}

impl VoxelGame {
    /// 取相机附近由信号点亮的灯头，给出稳定编号、灯心、灯型及服务端画面时钟。
    /// 最多送出 128 盏，优先近区块。基础画法可直接跳过这次读取。
    pub fn circuit_lamps(&self, eye: DVec3, mut emit: impl FnMut(u64, DVec3, Fixture, u64)) {
        let lamps = &self.dim.rigs.lamps;
        if !self.remote_ready() || !self.landed() || lamps.chunks.is_empty() {
            return;
        }
        let [x, y, z] = eye.floor().to_array().map(|v| v as Coord);
        let center = BlockPos::new(x, y, z).chunk();
        // 普通世界也定期收到服务端的空间时钟。首包到来前先用环境快照的游戏时间。
        let now = match self.remote_space_ms() {
            0 => self.env.env.sim_ms(),
            ms => ms,
        };
        let selected = lamps.select(center, self.cutaway().map(Coord::from));
        for &(p, fixture) in &selected.lights {
            let at = DVec3::new(p.x as f64, p.y as f64, p.z as f64) + 0.5;
            emit(super::key(p).wrapping_add(2), at, fixture, now);
        }
        lamps.selected.set(Some(selected));
    }
}
