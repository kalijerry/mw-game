//! 计划展开：先用库存，再按选中的工艺卡补做。预览只读，不扣料、不占位。
//!
//! 首版算法放在策略接口后面，可以整体替换。

use std::collections::BTreeMap;

mod claims;
mod expansion;
pub(crate) use claims::Claims;
pub use expansion::Expansion;

use crate::card::{Card, CardBook, CardId};
use crate::media::Medium;
use crate::Key;

/// 资源标识 `(介质, 种类编号)`。
pub type Res = (Medium, Key);

/// 单条制作需求。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Request {
    /// 需求资源的介质。
    pub medium: Medium,
    /// 需求资源的编号。
    pub key: Key,
    /// 需求数量（物品按件，流体按毫升）。
    pub qty: u64,
}

/// 同一产物有多张卡时选哪一张。玩家在预览里换线就是换一个选择器。
pub trait Chooser {
    /// `makers` 已按优先级和卡编号排好，返回被选中的卡编号。
    fn pick(&self, res: Res, makers: &[&Card]) -> Option<CardId>;
}

/// 默认：优先级最高、编号最小的那张。
pub struct FirstMaker;

impl Chooser for FirstMaker {
    fn pick(&self, _: Res, makers: &[&Card]) -> Option<CardId> {
        makers.first().map(|c| c.id)
    }
}

/// 玩家指定某些产物走某张卡，其余走默认。指定的卡不存在时退回默认。
#[derive(Default)]
pub struct Overrides(pub BTreeMap<Res, CardId>);

impl Chooser for Overrides {
    fn pick(&self, res: Res, makers: &[&Card]) -> Option<CardId> {
        self.0
            .get(&res)
            .filter(|id| makers.iter().any(|c| c.id == **id))
            .copied()
            .or_else(|| FirstMaker.pick(res, makers))
    }
}

/// 计划中的一个制作步骤。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    /// 选用的工艺卡编号。
    pub card: CardId,
    /// 需要执行的批次数。
    pub batches: u64,
    /// 展开深度，原料一侧最深。
    pub depth: u32,
}

/// 计划展开失败的硬错误。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlanError {
    /// 请求列表为空或存在零数量需求。
    InvalidRequest,
    /// 选择器返回了不在候选列表中的工艺卡。
    InvalidChoice,
    /// 批次数、深度或总量发生溢出。
    Overflow,
}

/// 展开后的制作计划（预览只读结果）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    /// 非缺料错误，禁止确认半份计划。
    pub error: Option<PlanError>,
    /// 从库存里拿的数量。
    pub used: BTreeMap<Res, u64>,
    /// 计划执行的全部工艺卡步骤。
    pub steps: Vec<Step>,
    /// 缺口，原因可能是没有工艺卡或循环。
    pub missing: BTreeMap<Res, u64>,
    /// 发现的循环路径，如 锭 → 粉 → 锭。
    pub cycles: Vec<Vec<Key>>,
    /// 任务量：所有步骤输入的物品件数之和。
    pub volume: u64,
    /// 流体量：所有步骤流体输入的毫升之和。
    pub fluid_volume: u64,
}

impl Plan {
    /// 没有缺口也没有循环才能确认。
    pub fn confirmable(&self) -> bool {
        self.error.is_none() && self.missing.is_empty() && self.cycles.is_empty()
    }
}

/// 直接展开。后台分片预览可使用同一个 [Expansion] 逐步推进。
pub fn expand(
    book: &CardBook,
    stock: &BTreeMap<Res, u64>,
    requests: &[Request],
    chooser: &dyn Chooser,
) -> Plan {
    Expansion::new(book, stock, requests, chooser).finish()
}
