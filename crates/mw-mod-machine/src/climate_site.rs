//! 恒温区：看冷热的机器周围水平 6 格、上下 2 格内有炉子，又没有砖墙挡在中间时，
//! 记成不恒温（[`mw_machine::Machine::set_unsteady`]）。恒温做法停下，降级做法接手。

use crate::standoff_site::{between, shifted};
use mw_machine::Factory;
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, World, WorldEvent};
use std::collections::BTreeSet;

/// 水平方向的影响半径。
const REACH: i64 = 6;
/// 上下各查几格。
const HEIGHT: i64 = 2;
/// 算热源的方块名前缀；带档位的同类一并算。
const HEAT: [&str; 6] = [
    "furnace",
    "bulk_furnace",
    "foundry_controller",
    "annealing_furnace",
    "earth_kiln",
    "lime_kiln",
];
/// 能当隔热墙的方块。
const WALLS: [&str; 1] = ["base:brick"];

/// 世界里看冷热的机器。
#[derive(Debug, Default)]
pub(crate) struct ClimateSite {
    heat: BTreeSet<BlockId>,
    walls: Vec<BlockId>,
    rooms: BTreeSet<BlockPos>,
}

impl ClimateSite {
    pub(crate) fn new(blocks: &dyn BlockRegistry) -> Self {
        let mut heat = BTreeSet::new();
        for stem in HEAT {
            let tiers = (1..=7).map(|t| format!("base:{stem}_t{t}"));
            let names = std::iter::once(format!("base:{stem}")).chain(tiers);
            heat.extend(names.filter_map(|n| blocks.lookup(&n)));
        }
        Self {
            heat,
            walls: WALLS.iter().filter_map(|n| blocks.lookup(n)).collect(),
            rooms: BTreeSet::new(),
        }
    }

    pub(crate) fn apply(&mut self, factory: &mut Factory, world: &World, events: &[WorldEvent]) {
        let mut stale = BTreeSet::new();
        let mut all = false;
        for event in events {
            match *event {
                WorldEvent::BlockChanged { pos, .. } => {
                    if watches(factory, pos) {
                        self.rooms.insert(pos);
                    } else {
                        self.rooms.remove(&pos);
                    }
                    stale.extend(self.rooms.iter().filter(|r| near(**r, pos)));
                }
                WorldEvent::ChunkLoaded(at) => {
                    let Some(chunk) = world.chunk(at) else {
                        continue;
                    };
                    if chunk.present().any(|id| factory.machines.is_machine(id)) {
                        for (p, id) in chunk.iter() {
                            if factory.machines.is_machine(id) {
                                let pos = at.origin().offset([p.x, p.y, p.z].map(i32::from));
                                if watches(factory, pos) {
                                    self.rooms.insert(pos);
                                }
                            }
                        }
                    }
                    for pos in factory.machines.body_cells_in(at) {
                        if watches(factory, pos) {
                            self.rooms.insert(pos);
                        }
                    }
                    all = true;
                }
                WorldEvent::ChunkUnloaded(_) => {}
            }
        }
        if all {
            stale.extend(self.rooms.iter().copied());
        }
        for room in stale {
            let Some(id) = factory.machines.machine_at(room) else {
                continue;
            };
            let Some(unsteady) = self.heated(world, room) else {
                continue;
            };
            if factory.plant.machine(id).unsteady() != unsteady {
                factory.plant.machine_mut(id).set_unsteady(unsteady);
            }
        }
    }

    /// `None`：有格子没载入，判断不了。
    fn heated(&self, world: &World, room: BlockPos) -> Option<bool> {
        let mut unknown = false;
        for (dx, dz) in (-REACH..=REACH).flat_map(|x| (-REACH..=REACH).map(move |z| (x, z))) {
            let mut hot = false;
            for dy in -HEIGHT..=HEIGHT {
                match world.block(shifted(room, dx, dy, dz)) {
                    Some(b) => hot |= self.heat.contains(&b),
                    None => unknown = true,
                }
            }
            if !hot {
                continue;
            }
            let walled = between(dx, dz).any(|(x, z)| {
                let at = world.block(shifted(room, x, 0, z));
                at.is_some_and(|b| self.walls.contains(&b))
            });
            if !walled {
                return Some(true);
            }
        }
        (!unknown).then_some(false)
    }
}

fn near(room: BlockPos, p: BlockPos) -> bool {
    room.x.abs_diff(p.x) <= REACH as u64
        && room.z.abs_diff(p.z) <= REACH as u64
        && room.y.abs_diff(p.y) <= HEIGHT as u64
}

fn watches(factory: &Factory, pos: BlockPos) -> bool {
    factory
        .machines
        .machine_at(pos)
        .is_some_and(|id| factory.plant.machine(id).has_climate())
}
