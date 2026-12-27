//! 产量读数：每台机器做完的批次、每座厂房出厂的件数、每座多方块成没成形。

use crate::plants::plant_name;
use crate::FactoryState;
use mw_items::ItemId;
use mw_world::BlockPos;

/// 一座厂房的出货读数：（终端位置，厂房类型名，各登记键出厂件数）。
pub type PlantShipment = (BlockPos, &'static str, Vec<(String, u64)>);

/// 一台机器的产量读数。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MachineOutput {
    /// 机器所在方块。
    pub pos: BlockPos,
    /// 累计做完的批次数。
    pub done: u64,
    /// 一批的物品产出：（登记键，件数）。
    pub items: Vec<(String, u32)>,
    /// 一批的流体产出：（登记键，毫升）。
    pub fluids: Vec<(String, u32)>,
}

impl FactoryState {
    /// 每个厂房终端：（位置，厂房类型名，载入以来各种货出厂的件数）。
    pub fn plant_shipments(&self) -> Vec<PlantShipment> {
        let halls = self.plant.site.shipments();
        halls
            .filter_map(|(at, kind, goods)| {
                let goods = goods.into_iter();
                let goods = goods.filter_map(|(res, n)| Some((self.res_key(res)?.0, n)));
                Some((at, plant_name(kind)?, goods.collect()))
            })
            .collect()
    }

    /// 每个多方块控制器：（位置，成形时的蓝图编号）。
    pub fn structure_tally(&self) -> Vec<(BlockPos, Option<String>)> {
        self.structures.followed()
    }

    /// 坐标排在 `after` 之后的至多 `limit` 台机器。读到末尾后传 `None` 从头再来。
    pub fn machine_outputs(&self, after: Option<BlockPos>, limit: usize) -> Vec<MachineOutput> {
        let industry = &self.industry;
        let factory = &industry.shop.factory;
        (factory.machines.after(after).take(limit))
            .map(|(pos, id)| {
                let made = factory.plant.machine(id).produced();
                MachineOutput {
                    pos,
                    done: made.done,
                    items: (made.items.iter())
                        .map(|&(i, n)| (industry.items().get(ItemId(i)).key.clone(), n))
                        .collect(),
                    fluids: (made.fluids.iter())
                        .filter_map(|&(f, n)| Some((industry.fluid_key(f)?.to_owned(), n)))
                        .collect(),
                }
            })
            .collect()
    }
}
