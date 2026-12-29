//! 危险工序的隔离区：要拉开距离的机器（[`mw_machine::Machine::has_standoff`]）周围
//! 水平 4 格、上下 2 格内有别的机器，又没有土堤挡在中间时，记成“太挤”
//! （[`mw_machine::Machine::set_crowded`]），带隔离要求的配方不开工；别的配方照做。
//!
//! 只在相关区域有方块变化或区块载入时重查，结果只由方块摆法决定。标记随机器存档；
//! 要读的格子还没载入时沿用上次的结果。
//!
//! 看冷热的机器（[`mw_machine::Machine::has_climate`]）由 [`crate::climate_site`] 一并处理。

use crate::climate_site::ClimateSite;
use mw_machine::Factory;
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, World, WorldEvent};
use std::collections::BTreeSet;

/// 水平方向的隔离半径。
const REACH: i64 = 4;
/// 上下各查几格。
const HEIGHT: i64 = 2;
/// 能当土堤的方块。
const BANKS: [&str; 2] = ["base:dirt", "base:grass"];

/// 世界里要拉开距离的机器。
#[derive(Debug, Default)]
pub struct StandoffSite {
    banks: Vec<BlockId>,
    hazards: BTreeSet<BlockPos>,
    climate: ClimateSite,
}

/// 从原点到 `(dx, dz)` 这条水平线经过的中间格（不含两端）。
pub(crate) fn between(dx: i64, dz: i64) -> impl Iterator<Item = (i64, i64)> {
    let steps = dx.abs().max(dz.abs());
    let at = move |d: i64, i: i64| (2 * d * i + steps).div_euclid(2 * steps);
    (1..steps).map(move |i| (at(dx, i), at(dz, i)))
}

pub(crate) fn shifted(p: BlockPos, dx: i64, dy: i64, dz: i64) -> BlockPos {
    BlockPos::new(p.x + dx, p.y + dy, p.z + dz)
}

fn near(hazard: BlockPos, p: BlockPos) -> bool {
    hazard.x.abs_diff(p.x) <= REACH as u64
        && hazard.z.abs_diff(p.z) <= REACH as u64
        && hazard.y.abs_diff(p.y) <= HEIGHT as u64
}

impl StandoffSite {
    /// 按方块表认出土堤方块。
    pub fn new(blocks: &dyn BlockRegistry) -> Self {
        Self {
            banks: BANKS.iter().filter_map(|n| blocks.lookup(n)).collect(),
            hazards: BTreeSet::new(),
            climate: ClimateSite::new(blocks),
        }
    }

    /// 处理世界变化；要在工厂的机器表处理完同一批事件之后调用。
    pub fn apply(&mut self, factory: &mut Factory, world: &World, events: &[WorldEvent]) {
        self.climate.apply(factory, world, events);
        let mut stale = BTreeSet::new();
        // 有区块载入就全部重查一遍；逐个事件抄一遍清单，成批载入时是平方级的。
        let mut all = false;
        for event in events {
            match *event {
                WorldEvent::BlockChanged { pos, .. } => {
                    if needs_room(factory, pos) {
                        self.hazards.insert(pos);
                    } else {
                        self.hazards.remove(&pos);
                    }
                    stale.extend(self.hazards.iter().filter(|h| near(**h, pos)));
                }
                WorldEvent::ChunkLoaded(at) => {
                    let Some(chunk) = world.chunk(at) else {
                        continue;
                    };
                    if chunk.present().any(|id| factory.machines.is_machine(id)) {
                        for (p, id) in chunk.iter() {
                            if factory.machines.is_machine(id) {
                                let pos = at.origin().offset([p.x, p.y, p.z].map(i32::from));
                                if needs_room(factory, pos) {
                                    self.hazards.insert(pos);
                                }
                            }
                        }
                    }
                    for pos in factory.machines.body_cells_in(at) {
                        if needs_room(factory, pos) {
                            self.hazards.insert(pos);
                        }
                    }
                    // 邻近区块来了，隔离区也许第一次看得全。
                    all = true;
                }
                WorldEvent::ChunkUnloaded(_) => {}
            }
        }
        if all {
            // 本批里被拆掉的机器仍在 `stale` 里，照样查一遍（查不到机器就跳过）。
            stale.extend(self.hazards.iter().copied());
        }
        for hazard in stale {
            self.check(factory, world, hazard);
        }
    }

    fn check(&self, factory: &mut Factory, world: &World, hazard: BlockPos) {
        let Some(own) = factory.machines.machine_at(hazard) else {
            return;
        };
        let Some(crowded) = self.crowded(factory, world, hazard, own) else {
            return;
        };
        if factory.plant.machine(own).crowded() != crowded {
            factory.plant.machine_mut(own).set_crowded(crowded);
        }
    }

    /// `None`：有格子没载入，判断不了。
    fn crowded(&self, factory: &Factory, world: &World, h: BlockPos, own: usize) -> Option<bool> {
        let mut unknown = false;
        for (dx, dz) in (-REACH..=REACH).flat_map(|x| (-REACH..=REACH).map(move |z| (x, z))) {
            let neighbor = (-HEIGHT..=HEIGHT).any(|dy| {
                let at = factory.machines.machine_at(shifted(h, dx, dy, dz));
                at.is_some_and(|id| id != own)
            });
            if !neighbor {
                continue;
            }
            let mut banked = false;
            for (x, z) in between(dx, dz) {
                match world.block(shifted(h, x, 0, z)) {
                    Some(b) => banked |= self.banks.contains(&b),
                    None => unknown = true,
                }
            }
            if !banked && !unknown {
                return Some(true);
            }
        }
        (!unknown).then_some(false)
    }
}

fn needs_room(factory: &Factory, pos: BlockPos) -> bool {
    factory
        .machines
        .machine_at(pos)
        .is_some_and(|id| factory.plant.machine(id).has_standoff())
}

#[cfg(test)]
mod tests;
