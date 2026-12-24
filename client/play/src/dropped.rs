//! 底座通用的世界掉落载荷与安全物品表查询，不依赖任何玩法包类型。

use mw_items::{ItemDef, ItemId, ItemRegistry};
use mw_world::BlockPos;

/// 方块、容器或可选玩法包设备被拆毁或溢出时交回底座处理的物品与流体。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dropped {
    /// 掉落发生的世界方块坐标。
    pub pos: BlockPos,
    /// 要落地的物品 `(ItemId, count)` 列表。
    pub items: Vec<(u32, u32)>,
    /// 携带附加数据（如 `ench.v1`）的物品 `(ItemId, count, data_handle)` 列表；
    /// `data_handle` 与 `mw-drops` 一致：`DataId(n)` 编码为 `n + 1`。
    pub data_items: Vec<(u32, u32, u32)>,
    /// 无法放进背包、保留给流体处理方的流体 `(FluidId, ml)` 列表。
    pub fluids: Vec<(u32, u32)>,
}

/// 按编号安全读取物品定义；存档里残留的未知编号返回 `None` 而不是 panic。
pub(crate) fn item_def(items: &ItemRegistry, id: u32) -> Option<&ItemDef> {
    ((id as usize) < items.len()).then(|| items.get(ItemId(id)))
}
