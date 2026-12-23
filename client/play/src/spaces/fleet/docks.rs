//! 停稳的载具和站台、载具和载具之间的对接口：每帧看哪些对上了。货交给底座按搬运周期送，充电口把
//! 两边的电网接通，流体对接口按拍送液。电动机的用电也在这里交给工厂。
//!
//! 哪两个对得上由 `mw-fleet` 定，送多少由 `mw_mod_containers::dock` 定，用电由 `mw_factory_host::Current`
//! 定，与服务端相同。
use crate::base_state::CHESTS_ID;
use crate::game::VoxelGame;
use mw_factory_host::{charge_port, fluid_port};
use mw_fleet::{Mouth, Trade};
use mw_mod_containers::dock::dock;
use mw_mod_machine::MACHINE_ID;
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry};

/// 这种方块是不是对接口。
pub(super) fn mouth(registry: &dyn BlockRegistry, block: BlockId) -> Option<Mouth> {
    let name = &registry.def(block)?.name;
    if let Some(toward) = charge_port(name) {
        let trade = Trade::Power;
        return Some(Mouth { toward, trade });
    }
    if let Some(port) = fluid_port(name) {
        let trade = if port.sends {
            Trade::Pours
        } else {
            Trade::Drinks
        };
        let toward = port.toward;
        return Some(Mouth { toward, trade });
    }
    let d = dock(name)?;
    let trade = if d.sends { Trade::Sends } else { Trade::Takes };
    let toward = d.toward;
    Some(Mouth { toward, trade })
}

impl VoxelGame {
    /// 重新看一遍哪些对接口对上了，电动机要多少电。
    pub(super) fn join_docks(&mut self, now_ms: u64) {
        if self.remote_life.is_some() {
            return;
        }
        let beats = self.dim.spaces.works.pours.beats(now_ms);
        let host = &self.dim.spaces;
        let ports = &host.works.docks;
        let known = &self.dim.simulation.state().base.docks;
        let Some(yard) = host.yard.as_ref() else {
            return;
        };
        let (world, registry) = (self.dim.streamer.world(), &*self.registry);
        let ports = ports.iter().map(|(&(key, cell), &m)| (key, cell, m));
        let links = yard
            .fleet
            .docked(ports, |at| mouth(registry, world.block(at)?));
        let raw = |p: BlockPos| [p.x, p.y, p.z];
        let goods = links.goods.iter().map(|l| (raw(l.0), raw(l.1)));
        let goods: Vec<_> = goods.collect();
        let motors = yard.fleet.motors();
        let state = self.dim.simulation.state();
        let locks = &state.base.locks;
        let allows = |by, target| {
            let owner = locks.get(raw(by)).map_or(0, |a| a.owner());
            locks.allows(raw(target), owner)
        };
        let changes = state.factory.as_ref().map_or_else(Vec::new, |f| {
            let mut changes = f.current_changes(&links.power, &motors);
            changes.extend(f.pours(&links.fluids, beats, allows));
            changes
        });
        if goods != *known {
            if let Some(state) = self.dim.simulation.edit(CHESTS_ID) {
                state.base.docks = goods;
            }
        }
        if !changes.is_empty() {
            let state = self.dim.simulation.edit(MACHINE_ID);
            if let Some(factory) = state.and_then(|s| s.factory.as_mut()) {
                factory.apply_current(&changes);
            }
        }
        let factory = self.dim.simulation.state().factory.as_ref();
        if let Some(yard) = self.dim.spaces.yard.as_mut() {
            yard.meter.docked = links;
            if let Some(factory) = factory {
                yard.fleet.energize(|at| factory.motor_share(at));
            }
        }
    }
}
