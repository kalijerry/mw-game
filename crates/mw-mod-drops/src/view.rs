//! 只读视图：掉落域核对读到的全部状态。

use crate::DropsSystem;
use mw_drops::ItemDrop;
use mw_items::ItemId;

/// 掉落域的只读视图，由宿主实现。服务端由快照适配，单机直接借用 [`DropsSystem`]。
pub trait DropsRead {
    /// 中心在 `pos`、半径 `r`（米）以内的掉落物，按编号升序。
    fn near(&self, pos: [f32; 3], r: f32) -> Vec<&ItemDrop>;
    /// 按编号取掉落物。编号 0 保留给“新建”，永远取不到。
    fn get(&self, id: u64) -> Option<&ItemDrop>;
    /// 域内修订。提交改动掉落集合时加一，物理推进不加。
    fn rev(&self) -> u64;
    /// 稳定物品键对应的物品编号，未登记为 `None`。
    fn item_id(&self, key: &str) -> Option<u32>;
    /// 稳定物品键的单堆堆叠上限，未登记为 `None`。键里的附加数据不影响上限。
    fn max_stack(&self, key: &str) -> Option<u32>;
}

impl DropsRead for DropsSystem {
    fn near(&self, pos: [f32; 3], r: f32) -> Vec<&ItemDrop> {
        self.drops.near(pos, r)
    }

    fn get(&self, id: u64) -> Option<&ItemDrop> {
        self.drops.get(id).filter(|_| id != 0)
    }

    fn rev(&self) -> u64 {
        self.rev
    }

    fn item_id(&self, key: &str) -> Option<u32> {
        self.items.as_ref()?.id(key).map(|ItemId(i)| i)
    }

    fn max_stack(&self, key: &str) -> Option<u32> {
        let reg = self.items.as_ref()?;
        Some(reg.max_stack(reg.id(key)?))
    }
}
