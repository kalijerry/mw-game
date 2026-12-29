//! 变流柜、滤波组和吃它们好处的用电设备在世界里的位置。规则本身在 [`mw_power::convert`]。
//!
//! 变流柜贴着设备的任意一面就对它生效，一台柜能同时带周围六面的设备；
//! 滤波组贴着变流柜（或换流站）才算给它滤波。

use super::skeleton::{chunk_span, CableIndex};
use super::BusRun;
use super::CableMap;
use crate::Factory;
use mw_power::convert::{demand_permille, harmonic_capacity, Converter, LoadClass};
use mw_power::cooling::{cooled, heat_capacity, Cooler};
use mw_power::inverter::Inverter;
use mw_power::{Link, LinkKind};
use mw_world::{BlockId, BlockPos, Chunk, ChunkPos, Face};
use std::collections::{BTreeMap, BTreeSet};

mod inverters;
mod readout;
pub use readout::Cooling;
#[cfg(test)]
mod tests;

/// 这里登记的方块是什么。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConverterBlock {
    Cabinet(Converter),
    Filter,
    /// 贴着变流柜给它散热。
    Cooler(Cooler),
    /// 水冷散热器要贴着它才有循环水。
    Pipe,
    /// 光伏逆变器。
    Inverter(Inverter),
    /// 受变流柜影响的用电设备。
    Load(LoadClass),
}

#[derive(Default)]
pub(super) struct Converters {
    kinds: BTreeMap<BlockId, ConverterBlock>,
    at: BTreeMap<BlockPos, ConverterBlock>,
    /// 每座逆变站上次算到的接线板数。
    served: BTreeMap<BlockPos, usize>,
}

impl Converters {
    pub(super) fn set(&mut self, pos: BlockPos, block: BlockId) -> bool {
        match self.kinds.get(&block) {
            Some(&kind) => self.at.insert(pos, kind) != Some(kind),
            None => self.at.remove(&pos).is_some(),
        }
    }

    pub(super) fn reconcile(&mut self, c: ChunkPos, chunk: &Chunk) -> bool {
        if self.kinds.is_empty() {
            return false;
        }
        let mut found = BTreeMap::new();
        if chunk.palette().iter().any(|b| self.kinds.contains_key(b)) {
            let origin = c.origin();
            for (l, block) in chunk.iter() {
                if let Some(&kind) = self.kinds.get(&block) {
                    let pos = origin.offset([l.x.into(), l.y.into(), l.z.into()]);
                    found.insert(pos, kind);
                }
            }
        }
        let stale: Vec<BlockPos> = self
            .at
            .range(chunk_span(c))
            .map(|(&p, _)| p)
            .filter(|p| p.chunk() == c && !found.contains_key(p))
            .collect();
        let mut changed = !stale.is_empty();
        for p in stale {
            self.at.remove(&p);
        }
        for (p, kind) in found {
            changed |= self.at.insert(p, kind) != Some(kind);
        }
        changed
    }

    /// 贴着 `pos` 的散热器能带多少热。
    fn heat_at(&self, pos: BlockPos) -> usize {
        let coolers = Face::ALL.iter().filter_map(|&f| {
            let q = pos.neighbor(f);
            match self.at.get(&q) {
                Some(&ConverterBlock::Cooler(c)) => {
                    Some((c, self.beside(q).any(|b| b == ConverterBlock::Pipe)))
                }
                _ => None,
            }
        });
        heat_capacity(coolers)
    }

    /// 柜此刻带几台设备、散得掉几台的热。
    fn cooling(&self, cabinet: BlockPos) -> (usize, usize) {
        let load = self
            .beside(cabinet)
            .filter(|b| matches!(b, ConverterBlock::Load(_)))
            .count();
        (load, self.heat_at(cabinet))
    }

    /// 柜和滤波组的位置。用电设备本身已经在机器清单里，不重复报。
    pub(super) fn positions(&self) -> impl Iterator<Item = BlockPos> + '_ {
        self.at
            .iter()
            .filter(|(_, k)| {
                matches!(
                    k,
                    ConverterBlock::Cabinet(_)
                        | ConverterBlock::Filter
                        | ConverterBlock::Inverter(_)
                )
            })
            .map(|(&p, _)| p)
    }

    fn beside(&self, pos: BlockPos) -> impl Iterator<Item = ConverterBlock> + '_ {
        Face::ALL
            .iter()
            .filter_map(move |&f| self.at.get(&pos.neighbor(f)).copied())
    }

    pub(super) fn has_filter(&self, pos: BlockPos) -> bool {
        self.beside(pos).any(|b| b == ConverterBlock::Filter)
    }

    /// 没滤波的变流柜让它碰到的电网（自身或旁边设备接着的电缆网）里的电缆降容。
    pub(super) fn derate(
        &self,
        links: &mut [Link],
        cables: &CableIndex,
        attach: &BTreeMap<BlockPos, usize>,
        nodes: usize,
    ) {
        let noisy: Vec<BlockPos> = self
            .at
            .iter()
            .filter(|(_, k)| {
                matches!(
                    k,
                    ConverterBlock::Cabinet(_) | ConverterBlock::Inverter(Inverter::Central)
                )
            })
            .map(|(&p, _)| p)
            .filter(|&p| !self.has_filter(p))
            .collect();
        if noisy.is_empty() {
            return;
        }
        let mut parent: Vec<usize> = (0..nodes).collect();
        for l in links.iter() {
            if matches!(l.kind, LinkKind::Cable { .. }) {
                let (a, b) = (root(&mut parent, l.a), root(&mut parent, l.b));
                parent[a.max(b)] = a.min(b);
            }
        }
        let mut count: BTreeMap<usize, usize> = BTreeMap::new();
        for pos in noisy {
            let mut touched = BTreeSet::new();
            for f in Face::ALL {
                let q = pos.neighbor(f);
                if let Some(n) = cables.get(q) {
                    touched.insert(root(&mut parent, n));
                }
                if matches!(self.at.get(&q), Some(ConverterBlock::Load(_))) {
                    if let Some(&n) = attach.get(&q) {
                        touched.insert(root(&mut parent, n));
                    }
                }
            }
            for net in touched {
                *count.entry(net).or_default() += 1;
            }
        }
        for l in links {
            if matches!(l.kind, LinkKind::Cable { .. }) {
                if let Some(&n) = count.get(&root(&mut parent, l.a)) {
                    l.capacity = harmonic_capacity(l.capacity, n);
                }
            }
        }
    }

    /// 每台受影响设备现在的耗电千分比。
    fn demands(&self) -> impl Iterator<Item = (BlockPos, u32)> + '_ {
        self.at.iter().filter_map(|(&pos, &kind)| {
            let ConverterBlock::Load(class) = kind else {
                return None;
            };
            let permille = Face::ALL.iter().filter_map(|&f| {
                let q = pos.neighbor(f);
                let Some(&ConverterBlock::Cabinet(c)) = self.at.get(&q) else {
                    return None;
                };
                let (heat, capacity) = self.cooling(q);
                Some(cooled(demand_permille(class, [c]), heat, capacity))
            });
            Some((pos, permille.min().unwrap_or(1000)))
        })
    }
}

fn root(parent: &mut [usize], mut n: usize) -> usize {
    while parent[n] != n {
        parent[n] = parent[parent[n]];
        n = parent[n];
    }
    n
}

impl CableMap {
    /// `pos` 处变流柜或逆变站的散热读数。
    pub fn cooling_at(&self, pos: BlockPos) -> Option<Cooling> {
        self.converters.readout(pos)
    }

    /// Turn the length derating of alternating busbars off or back on.
    pub fn set_flat_busbars(&mut self, flat: bool) {
        self.layout = None;
        self.flat_busbars = flat;
    }

    pub(super) fn ac_rule(&self) -> Option<mw_power::convert::AcRule> {
        (!self.flat_busbars).then(Default::default)
    }

    /// The derated busbar run at `pos`, if that run is too long for its rating.
    pub fn long_bus_run(&self, pos: BlockPos) -> Option<BusRun> {
        self.bus.long_run(pos, self.ac_rule()?)
    }

    /// Register a converter cabinet, a harmonic filter or a load that cabinets help.
    pub fn register_converter(&mut self, block: BlockId, kind: ConverterBlock) {
        self.layout = None;
        self.converters.kinds.insert(block, kind);
    }

    pub(crate) fn is_converter(&self, block: BlockId) -> bool {
        self.converters.kinds.contains_key(&block)
    }

    /// Whether `block` reads touching cables (cabinets and central inverters).
    pub(super) fn is_converter_grid_side(&self, block: BlockId) -> bool {
        matches!(
            self.converters.kinds.get(&block),
            Some(ConverterBlock::Cabinet(_) | ConverterBlock::Inverter(Inverter::Central))
        )
    }
}

impl Factory {
    /// Give every affected machine the demand its neighbouring cabinets allow. Batches
    /// already running keep the power they started with.
    pub(crate) fn apply_converters(&mut self) {
        for (pos, permille) in self.cables.converters.demands() {
            if let Some(id) = self.machines.machine_at(pos) {
                self.plant.machine_mut(id).set_demand_permille(permille);
            }
        }
    }
}
