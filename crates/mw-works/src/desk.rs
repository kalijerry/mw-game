//! 一张统筹台：排队的总单、各厂的份额、补产和备货。
//!
//! 每秒走一次：先收各厂的成品，再按需要重新拆单，最后把料送进还没吃饱的厂。
//! 份额每 [`REPLAN_MS`] 用眼下的库存重算，厂房停了、拆了、快了慢了，下一次重算就换人做。

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use mw_world::BlockPos;

use crate::order::{Io, Kind, Order, MAX_ORDERS, QTYS};
use crate::site::Net;
use crate::{split, Item};

/// 多久重新拆一次单，毫秒。
pub(crate) const REPLAN_MS: u64 = 10_000;
/// 一次给一座厂送够做多久的料，毫秒；最慢的一环送双份。
const LOT_MS: u64 = 20_000;
/// 厂房闲着这么久还没交货，就当那批料做不出来了，毫秒。
const QUIET_MS: u64 = 30_000;
/// 最多给几种货留备货。
const MAX_RESERVES: usize = 4;
/// 备货的下限和上限，件。
const RESERVE: (u64, u64) = (16, 4_096);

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

type LineKey = (BlockPos, Item);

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
        for line in self.lines.values_mut() {
            line.left = 0;
        }
    }

    /// 走一秒。`asks` 是别的维度要这张网供的货。
    pub fn tick(&mut self, net: &Net, asks: &BTreeMap<Item, u64>, io: &mut dyn Io) {
        self.collect(net, io);
        self.settle(net);
        if self.orders.front().is_some_and(|o| o.made >= o.qty) {
            let done = self.orders.pop_front();
            self.finished += u32::from(done.is_some_and(|o| o.kind == Kind::Own));
            self.boosted = false;
            self.replan_now();
        }
        self.since_ms += 1_000;
        if self.since_ms >= REPLAN_MS {
            self.since_ms = 0;
            self.volunteer(net, asks, io);
            self.replan(net, io);
        }
        self.feed(net, io);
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
                    if let Some(order) = self.orders.front_mut().filter(|o| o.item == item) {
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

    fn replan(&mut self, net: &Net, io: &mut dyn Io) {
        for line in self.lines.values_mut() {
            (line.left, line.ms) = (0, 0);
        }
        self.short.clear();
        self.slowest = None;
        let Some(order) = self.orders.front().cloned() else {
            return;
        };
        let rest = order
            .qty
            .saturating_sub(order.made + self.in_work(order.item));
        let mut have = |item| io.stock(net.desk, item) + self.in_work(item);
        let Some(plan) = split(order.item, rest, &net.floors, &mut have) else {
            // 会做它的厂都不在了：等厂回来，或玩家撤单。
            return;
        };
        for task in &plan.tasks {
            let key = (net.floors[task.floor].terminal, task.item);
            let line = self.lines.entry(key).or_default();
            (line.left, line.ms) = (task.qty, task.ms);
        }
        for &item in plan.short.keys() {
            let all = plan.uses.get(&item).copied().unwrap_or(0);
            io.restock(net.desk, item, all);
        }
        // 一样慢时先管上游的。
        let slowest = plan
            .tasks
            .iter()
            .rev()
            .max_by_key(|t| t.ms)
            .map(|t| (net.floors[t.floor].terminal, t.item));
        self.slowest = slowest;
        self.short = plan.short;
        // 最慢的一环断了货，下游就得干等：这种货记下来，以后闲时备着。
        if let Some((_, item)) = slowest.filter(|s| s.1 != order.item) {
            if order.kind == Kind::Own && io.stock(net.desk, item) == 0 {
                let used = plan.uses.get(&item).copied().unwrap_or(0);
                self.remember(item, (used / 4).clamp(RESERVE.0, RESERVE.1));
                self.boosts += u32::from(!self.boosted);
                self.boosted = true;
            }
        }
    }

    fn remember(&mut self, item: Item, n: u64) {
        let kept = self.reserves.entry(item).or_default();
        *kept = (*kept).max(n);
        if self.reserves.len() > MAX_RESERVES {
            // 挤掉备得最少的老货，不挤刚记下的。
            let others = self.reserves.iter().filter(|r| *r.0 != item);
            if let Some(&least) = others.min_by_key(|r| (r.1, r.0)).map(|r| r.0) {
                self.reserves.remove(&least);
            }
        }
    }

    /// 最慢的一环先挑料，其余按还要做多久排。
    fn feed(&mut self, net: &Net, io: &mut dyn Io) {
        let mut turn: Vec<LineKey> = self.lines.keys().copied().collect();
        let slowest = self.slowest;
        turn.sort_by_key(|k| (Some(*k) != slowest, std::cmp::Reverse(self.lines[k].ms), *k));
        for key in turn {
            let Some(line) = self.lines.get_mut(&key).filter(|l| l.left > 0) else {
                continue;
            };
            let Some(floor) = net.floors.iter().find(|f| f.terminal == key.0) else {
                line.waiting = true;
                continue;
            };
            let lots = if Some(key) == slowest { 2 } else { 1 };
            let lot = lot(line.left, line.ms);
            if line.in_work >= lot * lots {
                line.waiting = false;
                continue;
            }
            let Some(load) = floor.load(key.1, lot) else {
                continue;
            };
            line.waiting = !io.feed(&floor.feeds, &load.inputs);
            if !line.waiting {
                line.ms -= line.ms * lot / line.left;
                line.left -= lot;
                line.in_work += lot;
                line.quiet_ms = 0;
            }
        }
    }
}

/// 一次送几件的料：够做 [`LOT_MS`]，至少一件。
fn lot(left: u64, ms: u64) -> u64 {
    let n = u128::from(left) * u128::from(LOT_MS) / u128::from(ms.max(1));
    (n as u64).clamp(1, left)
}
