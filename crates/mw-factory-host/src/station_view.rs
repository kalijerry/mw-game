//! 发电站控制台：方块认出来，读数从发电设备站点取，单机与服务端共用。

use crate::FactoryState;
use mw_mod_machine::MachineOverview;
use mw_mod_powerplant::{PartView, StationView, STATION_RADIUS};
use mw_world::{BlockAccess, BlockPos, Coord, World};

impl FactoryState {
    /// `pos` 处是大型设备的部件时给出它的现状，单机与服务端共用。
    pub fn part_view(&self, world: &World, pos: BlockPos) -> Option<PartView> {
        self.powerplants.part_view(world, pos)
    }

    /// 汽轮机或大堆芯的进汽阀/功率范围，或泄压阀的开关；小堆芯（开关停堆）返回 `None`。
    pub fn turbine_valve(&self, pos: BlockPos) -> Option<(u64, u64, u64)> {
        crate::valve::range(&self.powerplants, &self.industry.shop.factory, pos)
    }

    /// 拨动 [`Self::turbine_valve`] 给出的阀；那里没有能手动调的阀返回 `false`。
    pub fn set_turbine_valve(&mut self, pos: BlockPos, value: u64) -> bool {
        let factory = &mut self.industry.shop.factory;
        crate::valve::set(&self.powerplants, factory, pos, value)
    }

    /// `pos` 处是控制台时给出它管得到的发电设备；是信息屏时只给屏上那一台；都不是为 `None`。
    /// `allowed` 回答这名玩家能不能碰那一座设备。
    pub fn station_view(
        &self,
        world: &World,
        pos: BlockPos,
        allowed: impl Fn([Coord; 3]) -> bool,
    ) -> Option<StationView> {
        let block = world.block(pos)?;
        if self.powerplants.is_screen(block) {
            let view = self.powerplants.screen(pos, |p| allowed([p.x, p.y, p.z]));
            return Some(view);
        }
        self.powerplants
            .is_console(block)
            .then(|| self.powerplants.station(pos, |p| allowed([p.x, p.y, p.z])))
    }

    /// `pos` 处是控制台时给出它管得到的加工机器；不是为 `None`。`allowed` 同 [`Self::station_view`]。
    pub fn machine_overview(
        &self,
        world: &World,
        pos: BlockPos,
        allowed: impl Fn([Coord; 3]) -> bool,
    ) -> Option<MachineOverview> {
        let block = world.block(pos)?;
        self.powerplants.is_console(block).then(|| {
            self.industry.shop.overview_with_bottlenecks(
                pos,
                STATION_RADIUS,
                |p| allowed([p.x, p.y, p.z]),
                Some(&|p| self.plant_device_running(p).is_none()),
            )
        })
    }
}
