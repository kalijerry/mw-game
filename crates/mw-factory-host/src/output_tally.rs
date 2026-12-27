//! 机器产量读数：按坐标分页读出每台机器做完的批次数和每批产出的登记键。

use crate::FactoryState;
use mw_items::ItemId;
use mw_world::BlockPos;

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
