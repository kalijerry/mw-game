//! 单台机器开过且做完的批次数和每批产出。只读，给外面做产量统计，不参与结算。

use crate::{BlockEntities, FluidId, ItemId, Machine};
use mw_world::BlockPos;

/// 某一刻的产量读数。两次读数的 `done` 之差乘以每批产出，就是这段时间做出来的量。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Produced {
    /// 累计做完的批次数。
    pub done: u64,
    /// 一批的物品产出。
    pub items: Vec<(ItemId, u32)>,
    /// 一批的流体产出（毫升）。
    pub fluids: Vec<(FluidId, u32)>,
    /// 一批用掉的物品。
    pub used_items: Vec<(ItemId, u32)>,
    /// 一批用掉的流体（毫升）。
    pub used_fluids: Vec<(FluidId, u32)>,
    /// 读数时有批次在做：上面的产出和用料就是这一批的。
    pub running: bool,
}

impl Machine {
    /// 在做的批次决定每批产出；空闲时取当前订单的配方。
    pub fn produced(&self) -> Produced {
        let done = self.next_seq.saturating_sub(self.batches.len() as u64);
        let batch = self.batches.iter().next();
        let mut out = Produced {
            done,
            running: batch.is_some(),
            ..Default::default()
        };
        if let Some(b) = batch {
            (out.items, out.fluids) = (b.outputs.to_vec(), b.fluid_out.to_vec());
            (out.used_items, out.used_fluids) = (b.inputs.to_vec(), b.fluid_in.to_vec());
        } else if let Some(o) = self.order.as_ref() {
            let r = &o.recipe;
            (out.items, out.fluids) = (r.outputs.clone(), r.fluids.outputs.clone());
            (out.used_items, out.used_fluids) = (r.inputs.clone(), r.fluids.inputs.clone());
        }
        out
    }
}

impl BlockEntities {
    /// 坐标排在 `after` 之后的机器（方块坐标、机器编号），升序。
    pub fn after(&self, after: Option<BlockPos>) -> impl Iterator<Item = (BlockPos, usize)> + '_ {
        use std::ops::Bound::{Excluded, Unbounded};
        let from = after.map_or(Unbounded, Excluded);
        self.at.range((from, Unbounded)).map(|(&p, &id)| (p, id))
    }
}
