//! 给窗口看的只读状态。

use std::collections::BTreeMap;

use mw_world::BlockPos;

use crate::order::QTYS;
use crate::site::{Block, PAGE};
use crate::{Item, Order, Works};

/// 统筹台此刻怎样。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeskState {
    /// 没接电或电不够。
    NoPower,
    /// 没连上有盘的库网，或同一张库网里已经有别的统筹台在管。
    Spare,
    /// 库网里没有装了厂务口的厂房。
    NoFloor,
    /// 没有总单。
    Idle,
    /// 正在做。
    Running,
    /// 缺料：没有厂会做，库里也不够。
    Short,
    /// 会做这种货的厂房都不在。
    NoMaker,
}

/// 一座厂分到的一份。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LineView {
    /// 厂房终端。
    pub floor: BlockPos,
    /// 做什么。
    pub item: Item,
    /// 还没送料的件数。
    pub left: u64,
    /// 在厂里做着的件数。
    pub in_work: u64,
    /// 等着料送不进去。
    pub waiting: bool,
    /// 是不是最慢的一环。
    pub slowest: bool,
}

/// 统筹台页面要的全部内容。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeskView {
    /// 状态。
    pub state: DeskState,
    /// 接着几座厂。
    pub floors: u32,
    /// 总单，正在做的在最前。
    pub orders: Vec<Order>,
    /// 各厂的份额。
    pub lines: Vec<LineView>,
    /// 缺的料。
    pub short: Vec<(Item, u64)>,
    /// 这一页能下单的货。
    pub choices: Vec<Item>,
    /// 候选货不止一页。
    pub more: bool,
    /// 下一张总单几件。
    pub qty: u64,
    /// 备货开着没有。
    pub reserve: bool,
    /// 记着的备货。
    pub reserves: Vec<(Item, u64)>,
}

/// 打包器或拆包器页面要的内容。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DepotView {
    /// 是不是打包器。
    pub packer: bool,
    /// 有没有电。
    pub powered: bool,
    /// 频道，从 1 数。
    pub channel: u8,
    /// 打包器：别的维度正等着的货。
    pub asks: Vec<(Item, u64)>,
}

impl Works {
    /// `pos` 处统筹台的状态。
    pub fn desk_view(&self, pos: BlockPos) -> Option<DeskView> {
        let desk = self.desks.get(&pos)?;
        let powered = self.placed.get(&pos).is_some_and(|p| p.powered);
        let state = match desk.orders.front() {
            _ if !powered => DeskState::NoPower,
            _ if self.spare.contains(&pos) => DeskState::Spare,
            _ if desk.floors == 0 => DeskState::NoFloor,
            None => DeskState::Idle,
            Some(o) if !desk.choices.contains(&o.item) => DeskState::NoMaker,
            Some(_) if !desk.short.is_empty() => DeskState::Short,
            Some(_) => DeskState::Running,
        };
        let pages = desk.choices.len().div_ceil(PAGE).max(1);
        let from = usize::from(desk.page) % pages * PAGE;
        Some(DeskView {
            state,
            floors: desk.floors,
            orders: desk.orders.iter().cloned().collect(),
            lines: (desk.lines.iter())
                .map(|(key, l)| LineView {
                    floor: key.0,
                    item: key.1,
                    left: l.left,
                    in_work: l.in_work,
                    waiting: l.waiting && l.left > 0,
                    slowest: desk.slowest == Some(*key),
                })
                .collect(),
            short: pairs(&desk.short),
            choices: desk.choices.iter().skip(from).take(PAGE).copied().collect(),
            more: pages > 1,
            qty: QTYS[usize::from(desk.qty) % QTYS.len()],
            reserve: !desk.no_reserve,
            reserves: pairs(&desk.reserves),
        })
    }

    /// `pos` 处打包器或拆包器的状态。
    pub fn depot_view(&self, pos: BlockPos) -> Option<DepotView> {
        let placed = self.placed.get(&pos)?;
        let packer = match placed.block {
            Block::Packer => true,
            Block::Unpacker => false,
            Block::Desk | Block::Gate => return None,
        };
        let asks = self.asks.get(&pos);
        Some(DepotView {
            packer,
            powered: placed.powered,
            channel: placed.channel + 1,
            asks: asks.map(pairs).unwrap_or_default(),
        })
    }
}

fn pairs(goods: &BTreeMap<Item, u64>) -> Vec<(Item, u64)> {
    goods.iter().map(|(&item, &n)| (item, n)).collect()
}
