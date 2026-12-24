//! 世界命令和只读诊断。底座快照始终可用，工厂快照与命令随 `factory` 特性提供。

use crate::base_state::BaseSnapshot;
use crate::game::VoxelGame;

#[cfg(feature = "factory")]
use crate::production::PlayState;
#[cfg(feature = "factory")]
use mw_mod_fluidfield::FluidFieldSnapshot;
#[cfg(feature = "factory")]
use mw_mod_structure::StructureSnapshot;

/// 桌面工场的快照，来自正在推进的设备和库存。
///
/// 工厂按 50 毫秒一拍推进，两拍之间 `now_ms` 是世界时刻，设备数据停在上一拍。
#[cfg(feature = "factory")]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProductionSnapshot {
    pub now_ms: u64,
    pub machines: usize,
    pub furnaces: Vec<mw_mod_machine::FurnaceDiag>,
    pub racks: Vec<mw_mod_machine::RackDiag>,
    pub power_terminals: usize,
    pub fuel: u64,
    pub stored: u64,
    pub structures: StructureSnapshot,
    pub items_in_transit: u32,
    pub fluid_in_transit: u32,
    pub network_devices: usize,
    pub fields: FluidFieldSnapshot,
    pub loose_items: u64,
}

#[cfg(feature = "factory")]
impl PlayState {
    /// 把方块变化交给工厂，返回拆掉的机器、储罐与管线里掉出来的东西。
    pub(crate) fn factory_events(
        &mut self,
        world: &mw_world::World,
        registry: &dyn mw_world::BlockRegistry,
        device: &[mw_world::WorldEvent],
        all: &[mw_world::WorldEvent],
    ) -> Vec<crate::dropped::Dropped> {
        let Some(factory) = self.factory.as_mut() else {
            return Vec::new();
        };
        let mut chests = crate::factory_state::ChestsAdapter {
            chests: &mut self.base.chests,
            ports: self.base.locks.ports().clone(),
            vacuum: registry.lookup(mw_factory_host::VACUUM_BLOCK),
            furnaces: Some(&mut self.base.furnaces),
        };
        crate::factory_state::into_base_drops(factory.on_events_with_chests(
            world,
            device,
            all,
            &mut chests,
        ))
    }

    /// 载具和大环上的方块变化，坐标是口袋坐标，返回掉出来的东西。
    /// `world` 的附页里已经是新的方块，见 `mw_factory_host` 的 `aboard`。
    pub(crate) fn aboard_events(
        &mut self,
        world: &mw_world::World,
        registry: &dyn mw_world::BlockRegistry,
        events: &[mw_world::WorldEvent],
    ) -> Vec<crate::dropped::Dropped> {
        // 新放下的漏斗没开过窗口也要能吸料。
        crate::hopper::on_events(&mut self.base, world, registry, events);
        let Some(factory) = self.factory.as_mut() else {
            return Vec::new();
        };
        let mut chests = crate::factory_state::ChestsAdapter {
            chests: &mut self.base.chests,
            ports: self.base.locks.ports().clone(),
            vacuum: registry.lookup(mw_factory_host::VACUUM_BLOCK),
            furnaces: Some(&mut self.base.furnaces),
        };
        crate::factory_state::into_base_drops(factory.aboard_changed(world, events, &mut chests))
    }
}

impl VoxelGame {
    /// 底座只读摘要（无工厂依赖）。
    pub fn base_snapshot(&self) -> BaseSnapshot {
        self.dim
            .simulation
            .state()
            .base
            .snapshot(self.dim.simulation.now_ms())
    }
}
