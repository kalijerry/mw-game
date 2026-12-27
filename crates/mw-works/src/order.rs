//! 总单，以及统筹台向宿主要的那几样能力。

use std::collections::BTreeMap;

use mw_world::BlockPos;

use crate::Item;

/// 玩家最多排几张总单。
pub const MAX_ORDERS: usize = 4;
/// 一张总单可选的件数。
pub const QTYS: [u64; 7] = [1, 8, 64, 256, 1_024, 4_096, 16_384];

/// 统筹台够得着的库网和厂务口，由宿主实现。物品编号与 [`crate::Floor`] 里的相同。
pub trait Io {
    /// `at` 所在库网里某种货有几件。
    fn stock(&mut self, at: BlockPos, item: Item) -> u64;
    /// 从 `at` 所在库网取齐这些料：要么全取出来，要么什么都不动，返回 `false`。
    fn take(&mut self, at: BlockPos, goods: &BTreeMap<Item, u64>) -> bool;
    /// 把货放回 `at` 所在库网，返回放下几件。
    fn give(&mut self, at: BlockPos, item: Item, n: u64) -> u64;
    /// 把料塞进厂务口旁边的进料口，返回塞下几件。
    fn fill(&mut self, gate: BlockPos, item: Item, n: u64) -> u64;
    /// 把出料口里的货收进库网，返回收下的。
    fn collect(&mut self, gate: BlockPos) -> Vec<(Item, u64)>;
    /// 请库网用工艺卡把某种料补到 `target` 件；没有卡或做不了返回 `false`。
    fn restock(&mut self, at: BlockPos, item: Item, target: u64) -> bool;
}

/// 总单从哪来。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// 玩家下的。
    Own,
    /// 替别的维度的拆包器做的。
    Remote,
    /// 给拖过后腿的那种货攒备货。
    Reserve,
}

/// 一张总单。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Order {
    /// 要什么。
    pub item: Item,
    /// 要几件。
    pub qty: u64,
    /// 已经收进库网几件。
    pub made: u64,
    /// 从哪来。
    pub kind: Kind,
}
