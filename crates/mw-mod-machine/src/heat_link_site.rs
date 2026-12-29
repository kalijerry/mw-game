//! 热量互供：有可借热配方的机器（[`mw_machine::Machine::has_heat_links`]）水平四面挨着
//! 热源时记成“接上了热”（[`mw_machine::Machine::set_heat_linked`]）。铸造厂控制器自己
//! 借热只认转炉（初炼到精炼钢水不能凉），其余机器认铸造厂控制器：裂化反应器挨着
//! 再生器、连铸机挨着精炼炉。机器人坞借的不是热：主机位
//! 挨着充电换具架，换电换具快。
//!
//! 结果只由方块摆法决定，不入档：区块载入和方块变化时重算；邻格没载入时沿用上次结果。

use mw_machine::Factory;
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, World, WorldEvent};
use std::collections::BTreeSet;

/// 能供热的方块。
const HEATERS: [&str; 2] = ["base:foundry_controller_t3", "base:foundry_controller_t4"];
/// 铸造厂控制器的热源：刚出钢的转炉。
const CONVERTERS: [&str; 2] = ["base:steel_converter", "base:acid_converter"];
/// 借换具架的机器人坞。
const DOCKS: [&str; 3] = [
    "base:stw_haul_dock",
    "base:stw_fit_bay",
    "base:stw_wire_dock",
];
const RACKS: [&str; 1] = ["base:stw_tool_rack"];
const SIDES: [(i64, i64); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

/// 世界里能借热的机器。
#[derive(Debug, Default)]
pub struct HeatLinkSite {
    heaters: Vec<BlockId>,
    converters: Vec<BlockId>,
    docks: Vec<BlockId>,
    racks: Vec<BlockId>,
    takers: BTreeSet<BlockPos>,
}

/// `pos` 是不是一台能借热机器的主格。整机的占位格也认得出机器，但要按主格的邻格算。
fn takes_heat(factory: &Factory, world: &World, pos: BlockPos) -> bool {
    let main = world
        .block(pos)
        .is_some_and(|b| factory.machines.is_machine(b));
    main && factory
        .machines
        .machine_at(pos)
        .is_some_and(|id| factory.plant.machine(id).has_heat_links())
}

impl HeatLinkSite {
    /// 按方块表认出热源方块。
    pub fn new(blocks: &dyn BlockRegistry) -> Self {
        Self {
            heaters: HEATERS.iter().filter_map(|n| blocks.lookup(n)).collect(),
            converters: CONVERTERS.iter().filter_map(|n| blocks.lookup(n)).collect(),
            docks: DOCKS.iter().filter_map(|n| blocks.lookup(n)).collect(),
            racks: RACKS.iter().filter_map(|n| blocks.lookup(n)).collect(),
            takers: BTreeSet::new(),
        }
    }

    /// 处理世界变化；要在工厂的机器表处理完同一批事件之后调用。
    pub fn apply(&mut self, factory: &mut Factory, world: &World, events: &[WorldEvent]) {
        let mut stale = BTreeSet::new();
        let mut all = false;
        for event in events {
            match *event {
                WorldEvent::BlockChanged { pos, .. } => {
                    if takes_heat(factory, world, pos) {
                        self.takers.insert(pos);
                        stale.insert(pos);
                    } else {
                        self.takers.remove(&pos);
                    }
                    let beside = SIDES.map(|(dx, dz)| BlockPos::new(pos.x + dx, pos.y, pos.z + dz));
                    stale.extend(beside.iter().filter(|p| self.takers.contains(p)));
                }
                WorldEvent::ChunkLoaded(at) => {
                    let Some(chunk) = world.chunk(at) else {
                        continue;
                    };
                    if chunk.present().any(|id| factory.machines.is_machine(id)) {
                        for (p, id) in chunk.iter() {
                            if factory.machines.is_machine(id) {
                                let pos = at.origin().offset([p.x, p.y, p.z].map(i32::from));
                                if takes_heat(factory, world, pos) {
                                    self.takers.insert(pos);
                                }
                            }
                        }
                    }
                    all = true;
                }
                WorldEvent::ChunkUnloaded(_) => {}
            }
        }
        if all {
            stale.extend(self.takers.iter().copied());
        }
        for pos in stale {
            self.check(factory, world, pos);
        }
    }

    fn check(&self, factory: &mut Factory, world: &World, pos: BlockPos) {
        let Some(own) = factory.machines.machine_at(pos) else {
            return;
        };
        let block = world.block(pos);
        let is = |list: &[BlockId]| block.is_some_and(|b| list.contains(&b));
        let sources = if is(&self.heaters) {
            &self.converters
        } else if is(&self.docks) {
            &self.racks
        } else {
            &self.heaters
        };
        let mut unknown = false;
        let linked = SIDES.iter().any(|&(dx, dz)| {
            let block = world.block(BlockPos::new(pos.x + dx, pos.y, pos.z + dz));
            unknown |= block.is_none();
            block.is_some_and(|b| sources.contains(&b))
        });
        if (linked || !unknown) && factory.plant.machine(own).heat_linked() != linked {
            factory.plant.machine_mut(own).set_heat_linked(linked);
        }
    }
}
