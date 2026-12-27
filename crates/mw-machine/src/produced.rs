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
}

impl Machine {
    /// 在做的批次决定每批产出；空闲时取当前订单的配方。
    pub fn produced(&self) -> Produced {
        let done = self.next_seq.saturating_sub(self.batches.len() as u64);
        let (items, fluids) = match (self.batches.iter().next(), self.order.as_ref()) {
            (Some(b), _) => (b.outputs.to_vec(), b.fluid_out.to_vec()),
            (None, Some(o)) => (o.recipe.outputs.clone(), o.recipe.fluids.outputs.clone()),
            (None, None) => Default::default(),
        };
        Produced {
            done,
            items,
            fluids,
        }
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
