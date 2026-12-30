//! 激光工位接线：记下世界里的激光器、镜子、振源和地基，按 `mw_optics` 追光，把结果告诉工位机器。
//!
//! 照不到、太弱或太偏的工位停着（[`mw_machine::Machine::set_unserved`]），照到的带上精度和耗电
//! （[`mw_machine::Machine::set_beam`]）。件、见过的挡光格和上次的结果都写进存档，
//! 读档后旁边区块还没载入时照样开工。

use mw_machine::{Beam, Factory};
use mw_optics::{Band, Cell, Element, Heading, Job, Layout, Verdict};
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, World, WorldEvent, AIR};
use std::collections::{BTreeMap, BTreeSet};

mod save;

/// 会震的机器，不带 `base:`。
const SHAKERS: [&str; 12] = [
    "crusher",
    "crusher_t2",
    "crusher_t3",
    "crusher_t4",
    "crusher_t5",
    "press",
    "press_t2",
    "press_t3",
    "press_t4",
    "press_t5",
    "car_press_t4",
    "alum_press_t4",
];
const PAD: &str = "isolation_pad";

/// 光学件的方块名和它按朝向变成什么。
fn element(name: &str, heading: Heading) -> Option<Element> {
    let band = |b: &str| match b {
        "gas" => Some(Band::Gas),
        "crystal" => Some(Band::Crystal),
        "diode" => Some(Band::Diode),
        _ => None,
    };
    if let Some(b) = name.strip_suffix("_laser") {
        return Some(Element::Laser(band(b)?, heading));
    }
    if let Some(b) = name.strip_prefix("mirror_") {
        return Some(Element::Mirror(band(b)?, heading));
    }
    if let Some(b) = name.strip_prefix("splitter_") {
        return Some(Element::Splitter(band(b)?, heading));
    }
    let job = match name {
        "laser_cutter" => Job::Cut,
        "laser_welder" => Job::Weld,
        "laser_marker" => Job::Mark,
        "interferometer" => Job::Inspect,
        _ => return None,
    };
    Some(Element::Station(job))
}

/// 全部要认的方块名。
fn names() -> impl Iterator<Item = String> {
    let banded = ["gas", "crystal", "diode"].into_iter().flat_map(|b| {
        [
            format!("{b}_laser"),
            format!("mirror_{b}"),
            format!("splitter_{b}"),
        ]
    });
    let stations = [
        "laser_cutter",
        "laser_welder",
        "laser_marker",
        "interferometer",
        PAD,
    ];
    banded
        .chain(stations.map(String::from))
        .chain(SHAKERS.map(String::from))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Element(Element),
    Shaker,
    Pad,
}

/// 一个工位现在的光。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BeamState {
    /// 没有光照到。
    Dark,
    /// 光太弱。
    Weak,
    /// 精度太差。
    Scattered,
    /// 开着工，带精度和耗电百分比。
    Lit(Beam),
}

/// 世界里全部光学件和照到各工位的光。
#[derive(Debug, Default)]
pub struct OpticsSite {
    kinds: BTreeMap<BlockId, Kind>,
    /// 按 [`names`] 的顺序记下每个名字的各朝向，存档用序号不用方块编号。
    order: Vec<Vec<BlockId>>,
    pieces: BTreeMap<BlockPos, BlockId>,
    /// 光路上见过的挡光格。
    walls: BTreeSet<BlockPos>,
    /// 上次光走过的格子。
    path: BTreeSet<BlockPos>,
    stations: BTreeMap<BlockPos, BeamState>,
}

fn cell(p: BlockPos) -> Cell {
    [p.x, p.y, p.z]
}

fn pos([x, y, z]: Cell) -> BlockPos {
    BlockPos::new(x, y, z)
}

impl OpticsSite {
    /// 按方块表认出这些件；方块表里没有的跳过。
    pub fn new(blocks: &dyn BlockRegistry) -> Self {
        let mut kinds = BTreeMap::new();
        let mut order = Vec::new();
        for name in names() {
            order.push(Vec::new());
            let Some(first) = blocks.lookup(&format!("base:{name}")) else {
                continue;
            };
            for turn in 0..blocks.state(first).map_or(1, |s| s.kind.variants()) {
                let kind = match element(&name, Heading::from_turn(turn)) {
                    Some(e) => Kind::Element(e),
                    None if name == PAD => Kind::Pad,
                    None => Kind::Shaker,
                };
                let id = BlockId(first.0 + u32::from(turn));
                kinds.insert(id, kind);
                order.last_mut().into_iter().for_each(|v| v.push(id));
            }
        }
        Self {
            kinds,
            order,
            ..Self::default()
        }
    }

    /// `pos` 这个工位的光；不是激光工位为 `None`。
    pub fn station(&self, pos: BlockPos) -> Option<BeamState> {
        self.stations.get(&pos).copied()
    }

    /// 处理世界变化；光路上的东西变了才重追。
    pub fn apply(&mut self, factory: &mut Factory, world: &World, events: &[WorldEvent]) {
        let (mut touched, mut seen) = (false, false);
        for event in events {
            match *event {
                WorldEvent::BlockChanged { pos, new, .. } => {
                    let gone = self.pieces.remove(&pos).is_some();
                    let came = self.kinds.contains_key(&new);
                    if came {
                        self.pieces.insert(pos, new);
                    }
                    touched |= gone || came || self.path.contains(&pos);
                }
                WorldEvent::ChunkLoaded(at) => {
                    let Some(chunk) = world.chunk(at) else {
                        continue;
                    };
                    if !self.pieces.is_empty() {
                        let stale: Vec<BlockPos> = self
                            .pieces
                            .range(mw_world::chunk_slab(at))
                            .filter(|(p, id)| p.chunk() == at && world.block(**p) != Some(**id))
                            .map(|(p, _)| *p)
                            .collect();
                        for p in stale {
                            self.pieces.remove(&p);
                            touched = true;
                        }
                    }
                    if !self.path.is_empty() {
                        touched |= self
                            .path
                            .range(mw_world::chunk_slab(at))
                            .any(|p| p.chunk() == at);
                    }
                    if !chunk.present().any(|id| self.kinds.contains_key(&id)) {
                        continue;
                    }
                    seen = true;
                    let origin = at.origin();
                    chunk.for_each_matching(
                        |id| self.kinds.contains_key(&id),
                        |p, id| {
                            let pos = origin.offset([p.x, p.y, p.z].map(i32::from));
                            touched |= self.pieces.insert(pos, id) != Some(id);
                        },
                    );
                }
                WorldEvent::ChunkUnloaded(_) => {}
            }
        }
        if touched {
            self.solve(world);
        }
        if touched || seen {
            self.relink(factory);
        }
    }

    fn solve(&mut self, world: &World) {
        let mut layout = Layout::default();
        for (&p, id) in &self.pieces {
            match self.kinds.get(id) {
                Some(&Kind::Element(e)) => {
                    layout.elements.insert(cell(p), e);
                }
                Some(Kind::Shaker) => {
                    layout.shakers.insert(cell(p));
                }
                Some(Kind::Pad) => {
                    layout.pads.insert(cell(p));
                }
                None => {}
            }
        }
        // 没载入的格子按上次见到的算。
        let walls = &self.walls;
        let solution = layout.solve(&|c| match world.block(pos(c)) {
            Some(block) => block != AIR,
            None => walls.contains(&pos(c)),
        });
        self.path = solution.path.iter().copied().map(pos).collect();
        self.walls = (self.path.iter())
            .filter(|p| !self.pieces.contains_key(p))
            .filter(|&&p| match world.block(p) {
                Some(block) => block != AIR,
                None => self.walls.contains(&p),
            })
            .copied()
            .collect();
        self.stations = (solution.stations.into_iter())
            .map(|(c, verdict)| {
                let state = match verdict {
                    Verdict::Dark => BeamState::Dark,
                    Verdict::Weak => BeamState::Weak,
                    Verdict::Scattered => BeamState::Scattered,
                    Verdict::Lit(r) => BeamState::Lit(Beam {
                        quality: r.quality.min(100) as u8,
                        power_pct: r.band.power_pct() as u16,
                    }),
                };
                (pos(c), state)
            })
            .collect();
    }

    /// 把光告诉每台工位机器；机器晚于存档出现时靠它补上。
    pub fn relink(&self, factory: &mut Factory) {
        for (&pos, &state) in &self.stations {
            let Some(id) = factory.machines.machine_at(pos) else {
                continue;
            };
            let beam = match state {
                BeamState::Lit(beam) => Some(beam),
                _ => None,
            };
            // 读锁要在写之前放掉。
            let changed = {
                let old = factory.plant.machine(id);
                old.beam() != beam || old.is_unserved() != beam.is_none()
            };
            if changed {
                factory.plant.machine_mut(id).set_beam(beam);
                factory.plant.machine_mut(id).set_unserved(beam.is_none());
            }
        }
    }
}
