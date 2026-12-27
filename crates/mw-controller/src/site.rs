//! 宿主替控制器看世界的入口。

use crate::Store;
use mw_logistics::ItemId;
use mw_world::BlockPos;

/// 一台机器眼下的状态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    /// 在生产。
    Running,
    /// 缺料：每种缺的物品和做一批要的件数。只缺流体时列表为空。
    Missing(Vec<(ItemId, u32)>),
    /// 缺电。
    NoPower,
    /// 产物没处放。
    Blocked,
    /// 别的原因停着，含被开关停机。
    Idle,
}

/// 控制器执行程序时向宿主要的东西。
pub trait Site {
    /// 这一格的容器。
    fn store(&mut self, pos: BlockPos) -> Option<Store>;

    /// 这一格机器的状态；不是机器返回 `None`。
    fn status(&mut self, pos: BlockPos) -> Option<Status>;

    /// 控制器收到的信号强度，0 到 15。
    fn signal(&mut self) -> u8;

    /// 让库网里这种物品的现存加在途补到 `target`；重复调用不能重复下单。
    fn restock(&mut self, item: ItemId, target: u64);
}

/// 只会给容器的宿主：没有机器、信号和库网。
pub(crate) struct Stores<'a>(pub &'a mut dyn FnMut(BlockPos) -> Option<Store>);

impl Site for Stores<'_> {
    fn store(&mut self, pos: BlockPos) -> Option<Store> {
        (self.0)(pos)
    }

    fn status(&mut self, _: BlockPos) -> Option<Status> {
        None
    }

    fn signal(&mut self) -> u8 {
        0
    }

    fn restock(&mut self, _: ItemId, _: u64) {}
}
