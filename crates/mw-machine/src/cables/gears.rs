//! Gear blocks in the world, turned into `mw-geartrain` parts. A water wheel that
//! touches an axle end powers the train; a cableless machine on an axle end is its
//! load. A train that turns puts its machines on the wheel's grid node.

use super::skeleton::chunk_span;
use super::CableMap;
use mw_geartrain::{solve, Axis, Cell, Fault, Part, Side, Solved};
use mw_world::{BlockId, BlockPos, Chunk, ChunkPos, Face};
use std::collections::{BTreeMap, BTreeSet};

/// Demo values: a wooden wheel turns this fast and carries this much.
const WHEEL_RPM: f64 = 16.0;
const WHEEL_CAPACITY: f64 = 512.0;
/// Load a machine puts on the train for every turn per minute.
const MACHINE_IMPACT: f64 = 8.0;

#[derive(Default)]
pub(super) struct Gears {
    kinds: BTreeMap<BlockId, Part>,
    at: BTreeMap<BlockPos, Part>,
    /// The last network build's result, for the view and the crosshair card.
    solved: std::sync::RwLock<Solved>,
}

fn cell(p: BlockPos) -> Cell {
    [p.x, p.y, p.z]
}

fn pos(c: Cell) -> BlockPos {
    BlockPos::new(c[0], c[1], c[2])
}

impl Gears {
    pub(super) fn set(&mut self, at: BlockPos, block: BlockId) -> bool {
        match self.kinds.get(&block) {
            Some(&part) => self.at.insert(at, part) != Some(part),
            None => self.at.remove(&at).is_some(),
        }
    }

    pub(super) fn reconcile(&mut self, c: ChunkPos, chunk: &Chunk) -> bool {
        let has = chunk.palette().iter().any(|b| self.kinds.contains_key(b));
        let stale: Vec<BlockPos> = self
            .at
            .range(chunk_span(c))
            .map(|(&p, _)| p)
            .filter(|p| p.chunk() == c)
            .collect();
        if !has && stale.is_empty() {
            return false;
        }
        let origin = c.origin();
        let found: BTreeMap<BlockPos, Part> = chunk
            .iter()
            .filter(|_| has)
            .filter_map(|(l, b)| {
                let at = origin.offset([l.x.into(), l.y.into(), l.z.into()]);
                self.kinds.get(&b).map(|&part| (at, part))
            })
            .collect();
        let mut changed = false;
        for p in stale.into_iter().filter(|p| !found.contains_key(p)) {
            changed |= self.at.remove(&p).is_some();
        }
        for (p, part) in found {
            changed |= self.at.insert(p, part) != Some(part);
        }
        changed
    }

    /// Solve every train and hand the running ones' machines to their wheel.
    pub(super) fn couple(
        &self,
        loose: &BTreeSet<BlockPos>,
        attach: &mut BTreeMap<BlockPos, usize>,
        driven: &mut BTreeSet<BlockPos>,
    ) {
        if self.at.is_empty() {
            *self.solved.write().expect("gear result") = Solved::default();
            return;
        }
        let mut parts: BTreeMap<Cell, Part> =
            self.at.iter().map(|(&p, &k)| (cell(p), k)).collect();
        // Every cableless terminal beside a gear block is a machine on that train.
        for &p in self.at.keys() {
            for n in Face::ALL.map(|f| p.neighbor(f)) {
                if loose.contains(&n) && !self.at.contains_key(&n) {
                    let load = Part::Load {
                        impact: MACHINE_IMPACT,
                    };
                    parts.entry(cell(n)).or_insert(load);
                }
            }
        }
        let solved = solve(&parts);
        for train in &solved.trains {
            let Some(&wheel) = train.sources.first() else {
                continue;
            };
            if train.fault.is_some() || train.loads.is_empty() {
                continue;
            }
            let Some(&node) = attach.get(&pos(wheel)) else {
                continue;
            };
            for &load in &train.loads {
                attach.insert(pos(load), node);
            }
            driven.insert(pos(wheel));
        }
        *self.solved.write().expect("gear result") = solved;
    }
}

/// What one gear cell is doing.
#[derive(Clone, Copy, Debug)]
pub struct GearView {
    pub part: Part,
    /// Signed turns per minute, zero while the train is stopped.
    pub rpm: f64,
    /// The speed the train would run at, for the card while stopped.
    pub set_rpm: f64,
    pub phase: f64,
    pub demand: f64,
    pub capacity: f64,
    pub fault: Option<Fault>,
    /// The wheel powering the train.
    pub source: BlockPos,
}

impl CableMap {
    /// The gear part at `pos` and how its train turns; `None` off any train.
    pub fn gear_at(&self, pos: BlockPos) -> Option<GearView> {
        let &part = self.gears.at.get(&pos)?;
        let solved = self.gears.solved.read().expect("gear result");
        let turning = solved.cells.get(&cell(pos));
        let train = turning.map(|t| &solved.trains[t.train]);
        let fault = train.and_then(|t| t.fault);
        let set_rpm = turning.map_or(0.0, |t| t.rpm);
        Some(GearView {
            part,
            rpm: if fault.is_some() { 0.0 } else { set_rpm },
            set_rpm,
            phase: turning.map_or(0.0, |t| t.phase),
            demand: train.map_or(0.0, |t| t.demand),
            capacity: train.map_or(0.0, |t| t.capacity),
            fault,
            source: train.and_then(|t| t.sources.first()).map_or(pos, |&c| self::pos(c)),
        })
    }
    /// Register one gear block or water wheel under its block name.
    pub fn register_gear_block(&mut self, name: &str, block: BlockId) {
        if let Some(&(_, part)) = gear_blocks().iter().find(|(n, _)| n == name) {
            self.layout = None;
            self.gears.kinds.insert(block, part);
        }
    }
}

/// Every block name that is a gear train part.
pub fn gear_blocks() -> Vec<(String, Part)> {
    let mut out = Vec::new();
    for (axis, a) in [(Axis::X, "x"), (Axis::Y, "y"), (Axis::Z, "z")] {
        out.push((format!("base:gear_shaft_{a}"), Part::Shaft(axis)));
        out.push((format!("base:gear_small_{a}"), Part::Small(axis)));
        out.push((format!("base:gear_large_{a}"), Part::Large(axis)));
    }
    for (name, u, v) in corners() {
        out.push((format!("base:gear_corner_{name}"), Part::Corner(u, v)));
    }
    let wheel = Part::Source {
        rpm: WHEEL_RPM,
        capacity: WHEEL_CAPACITY,
    };
    out.push(("base:water_wheel_wood".into(), wheel));
    out
}

/// The twelve corner boxes by the two faces their axles leave from.
fn corners() -> impl Iterator<Item = (String, Side, Side)> {
    let sides = Axis::ALL.into_iter().flat_map(|axis| {
        [false, true].map(|positive| Side { axis, positive })
    });
    let all: Vec<Side> = sides.collect();
    let name = |s: Side| {
        let sign = if s.positive { 'p' } else { 'n' };
        format!("{sign}{}", ["x", "y", "z"][s.axis.index()])
    };
    let mut out = Vec::new();
    for (i, &u) in all.iter().enumerate() {
        for &v in &all[i + 1..] {
            if u.axis != v.axis {
                out.push((format!("{}_{}", name(u), name(v)), u, v));
            }
        }
    }
    out.into_iter()
}
