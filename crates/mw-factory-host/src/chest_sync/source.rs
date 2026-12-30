//! 服务端箱子存取接口与写回结果类型，供 [`super::ChestSync`] 与宿主实现复用。

use mw_logistics::store::Lane;
use mw_world::{BlockPos, Coord};
use std::collections::BTreeMap;
use std::sync::Arc;

/// 服务端箱子一格的内容。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceSlot {
    /// 普通物品：物品编号与件数。
    Plain(u32, u32),
    /// 带附加数据的物品，物品管不碰。
    Foreign,
}

/// 服务端箱子的存取接口，由宿主（服务端）实现。
pub trait ChestSource {
    /// 该坐标箱子的全部格子；没有这个箱子为 `None`。
    fn slots(&self, pos: [Coord; 3]) -> Option<Vec<Option<SourceSlot>>>;

    /// 该坐标是否存在箱子（供 [`super::ChestSync::clear_removed`] 免去整箱拷贝）。
    fn has_chest(&self, pos: [Coord; 3]) -> bool {
        self.slots(pos).is_some()
    }

    /// 该坐标容器的每格容量覆盖值（抽屉柜）；普通箱子为 `None`，按物品堆叠上限。
    /// 宿主在 [`ChestSource::write`] 里也应按它判断放不下的部分。
    fn slot_cap(&self, _pos: [Coord; 3]) -> Option<u32> {
        None
    }

    /// 抽屉柜的收货顺序，见 [`mw_logistics::store::ItemStore::rank`]。
    fn rank(&self, _pos: [Coord; 3]) -> i8 {
        0
    }

    /// 换算抽屉的大件到小件对照；其他容器为 `None`。
    fn conversion(&self, _pos: [Coord; 3]) -> Option<Arc<BTreeMap<u32, u32>>> {
        None
    }

    /// 合成器这类每格只收指定物品的容器的规则；别的容器为 `None`。
    fn lanes(&self, _pos: [Coord; 3]) -> Option<Vec<Lane>> {
        None
    }

    /// 写回变化的格子：`(格号, 新内容)`，`None` 为清空；箱子不存在则按 `len` 格新建。
    /// 放不下的部分（超过物品单格上限或越界）作为 `(物品编号, 件数)` 返回。
    fn write(
        &mut self,
        pos: [Coord; 3],
        len: usize,
        changes: &[(usize, Option<(u32, u32)>)],
    ) -> Vec<(u32, u32)>;

    /// 同 [`Self::write`]；若箱子原本存在且写入后内容与 `changes` 完全一致（无换算、无溢出），
    /// 返回本次写入在宿主变化清单中的序号，供下一轮跳过自写箱子的重复刷新。
    fn write_stamped(
        &mut self,
        pos: [Coord; 3],
        len: usize,
        changes: &[(usize, Option<(u32, u32)>)],
    ) -> (Vec<(u32, u32)>, Option<u64>) {
        (self.write(pos, len, changes), None)
    }
}

/// 一次写回的结果。
#[derive(Debug, Default, PartialEq, Eq)]
pub struct WriteBack {
    /// 是否改过服务端箱子（宿主据此标记容器域待存档）。
    pub touched: bool,
    /// 放不下的货物：位置、物品编号、件数，宿主应落成掉落物。
    pub overflow: Vec<(BlockPos, u32, u32)>,
}
