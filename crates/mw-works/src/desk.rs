//! 一张统筹台：排队的总单、各厂的份额、补产和备货。
//!
//! 每秒走一次：先收各厂的成品，再按需要重新拆单，最后把料送进还没吃饱的厂。
//! 份额每 [`REPLAN_MS`] 用眼下的库存重算，厂房停了、拆了、快了慢了，下一次重算就换人做。

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use mw_world::BlockPos;

use crate::feed::Held;
use crate::order::{Io, Kind, Order, MAX_ORDERS, QTYS};
use crate::site::Net;
use crate::Item;

mod plan;

/// 多久重新拆一次单，毫秒。
pub(crate) const REPLAN_MS: u64 = 10_000;
/// 算好了排产时多久重新拆一次单，毫秒。
const REPLAN_SCHEDULED_MS: u64 = 2_000;
/// 厂房闲着这么久还没交货，就当那批料做不出来了，毫秒。
const QUIET_MS: u64 = 30_000;

/// 一座厂做一种货的份额。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Line {
    /// 还没送料的件数。
    pub left: u64,
    /// 料已经送进去、货还没收回的件数。
    pub in_work: u64,
    /// 厂房闲着没交货多久了。
    pub quiet_ms: u64,
    /// 剩下的份额要做多久。
    pub ms: u64,
    /// 上一次想送料却没送成。
    pub waiting: bool,
}

pub(crate) type LineKey = (BlockPos, Item);

/// 一张统筹台的全部状态。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Desk {
    pub orders: VecDeque<Order>,
    /// [`QTYS`] 的下标。
    pub qty: u8,
    /// 候选货的第几页。
    pub page: u8,
    /// 备货开关关掉没有。
    pub no_reserve: bool,
    pub reserves: BTreeMap<Item, u64>,
    pub lines: BTreeMap<LineKey, Line>,
    /// 离上次拆单多久。
    pub since_ms: u64,
    pub short: BTreeMap<Item, u64>,
    pub slowest: Option<LineKey>,
    /// 算好了排产时，下一张总单也在做；这里记它做什么。
    pub second: Option<Item>,
    /// 这张总单补过产没有。
    pub boosted: bool,
    /// 还没上报的：做完的玩家总单、补产。
    pub finished: u32,
    pub boosts: u32,
    /// 各厂会做的货，只给窗口看。
    pub choices: Vec<Item>,
    /// 接着几座厂，只给窗口看。
    pub floors: u32,
}

impl Desk {
    fn in_work(&self, item: Item) -> u64 {
        let lines = self.lines.iter().filter(|(k, _)| k.1 == item);
        lines.map(|(_, l)| l.in_work).sum()
    }

    /// 排一张玩家的总单；排满了返回 `false`。自动的单子让位。
    pub fn place(&mut self, item: Item) -> bool {
        self.orders.retain(|o| o.kind == Kind::Own);
        if self.orders.len() >= MAX_ORDERS {
            return false;
        }
        let qty = QTYS[usize::from(self.qty) % QTYS.len()];
        self.orders.push_back(Order {
            item,
            qty,
            made: 0,
            kind: Kind::Own,
        });
        self.replan_now();
        true
    }

    /// 撤掉正在做的总单。已经送进厂的料照常做完，货进库网。
    pub fn cancel(&mut self) -> bool {
        let gone = self.orders.pop_front().is_some();
        self.boosted &= !gone;
        self.replan_now();
        gone
    }

    fn replan_now(&mut self) {
        self.since_ms = REPLAN_MS;
        self.second = None;
        for line in self.lines.values_mut() {
            line.left = 0;
        }
    }

    /// 别处送来了 `goods`：缺的那几种少缺一些，不等下次拆单。
    pub fn landed(&mut self, goods: &BTreeMap<Item, u64>) {
        self.short.retain(|item, n| {
            *n = n.saturating_sub(goods.get(item).copied().unwrap_or(0));
            *n > 0
        });
    }

    /// 走一秒。`asks` 是别的维度要这张网供的货。
    pub fn tick(
        &mut self,
        net: &Net,
        asks: &BTreeMap<Item, u64>,
        held: &mut Held,
        io: &mut dyn Io,
    ) {
        self.collect(net, io);
        self.settle(net);
        if self.orders.front().is_some_and(|o| o.made >= o.qty) {
            let done = self.orders.pop_front();
            self.finished += u32::from(done.is_some_and(|o| o.kind == Kind::Own));
            self.boosted = false;
            self.replan_now();
        }
        self.since_ms += 1_000;
        let every = if net.scheduled {
            REPLAN_SCHEDULED_MS
        } else {
            REPLAN_MS
        };
        if self.since_ms >= every {
            self.since_ms = 0;
            self.volunteer(net, asks, io);
            self.replan(net, io);
        }
        self.feed(net, held, io);
        self.lines.retain(|_, l| l.left > 0 || l.in_work > 0);
    }

    fn collect(&mut self, net: &Net, io: &mut dyn Io) {
        for floor in &net.floors {
            for &gate in &floor.takes {
                for (item, n) in io.collect(gate) {
                    if let Some(line) = self.lines.get_mut(&(floor.terminal, item)) {
                        line.in_work = line.in_work.saturating_sub(n);
                        line.quiet_ms = 0;
                    }
                    let ahead = usize::from(self.second == Some(item)) + 1;
                    let mut live = self.orders.iter_mut().take(ahead);
                    if let Some(order) = live.find(|o| o.item == item) {
                        order.made += n;
                    }
                }
            }
        }
    }

    /// 厂房闲了很久还没交齐的，划掉，下次拆单时补上。
    fn settle(&mut self, net: &Net) {
        for ((terminal, _), line) in &mut self.lines {
            let floor = net.floors.iter().find(|f| f.terminal == *terminal);
            if floor.is_some_and(|f| f.busy || f.stuck) {
                line.quiet_ms = 0;
                continue;
            }
            line.quiet_ms += 1_000;
            if line.quiet_ms >= QUIET_MS {
                (line.in_work, line.quiet_ms) = (0, 0);
            }
        }
    }

    /// 手上没有总单时自己找活：先供别的维度，再补备货。
    fn volunteer(&mut self, net: &Net, asks: &BTreeMap<Item, u64>, io: &mut dyn Io) {
        let makes: BTreeSet<Item> = net.floors.iter().flat_map(|f| f.products()).collect();
        for (&item, &n) in asks.iter().filter(|a| !makes.contains(a.0)) {
            io.restock(net.desk, item, n);
        }
        let mut lack = |desk: &Self, item: Item, want: u64| {
            let have = io.stock(net.desk, item) + desk.in_work(item);
            want.saturating_sub(have)
        };
        if self.orders.is_empty() {
            let asked = asks.iter().map(|(&i, &n)| (i, n, Kind::Remote));
            let kept = self.reserves.iter().filter(|_| !self.no_reserve);
            let kept = kept.map(|(&i, &n)| (i, n, Kind::Reserve));
            let next = asked
                .chain(kept)
                .filter(|(i, ..)| makes.contains(i))
                .map(|(item, want, kind)| (item, lack(self, item, want), kind))
                .find(|w| w.1 > 0);
            if let Some((item, qty, kind)) = next {
                self.orders.push_back(Order {
                    item,
                    qty,
                    made: 0,
                    kind,
                });
            }
        }
        self.choices = makes.into_iter().collect();
        self.floors = net.floors.len() as u32;
    }
}
