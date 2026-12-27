//! 重新拆单：把排在最前的总单分给各厂，并记下最慢、又断了货的那一环。

use std::collections::BTreeMap;

use super::Desk;
use crate::order::{Io, Kind, Order};
use crate::site::Net;
use crate::{split, Item, Split};

/// 最多给几种货留备货。
const MAX_RESERVES: usize = 4;
/// 备货的下限和上限，件。
const RESERVE: (u64, u64) = (16, 4_096);

impl Desk {
    /// 用眼下的库存重新拆单。
    pub(super) fn replan(&mut self, net: &Net, io: &mut dyn Io) {
        for line in self.lines.values_mut() {
            (line.left, line.ms) = (0, 0);
        }
        self.short.clear();
        self.slowest = None;
        // 平时一张做完再做下一张；算好了排产就让下一张也用上闲着的厂，先给前一张留够料。
        let ahead = if net.scheduled { 2 } else { 1 };
        let orders: Vec<Order> = self.orders.iter().take(ahead).cloned().collect();
        let mut promised: BTreeMap<Item, u64> = BTreeMap::new();
        self.second = None;
        for (i, order) in orders.iter().enumerate() {
            // 前一张自己要用的货不能同时算成后一张的成品。
            if i > 0 && (order.item == orders[0].item || promised.contains_key(&order.item)) {
                break;
            }
            if i > 0 {
                self.second = Some(order.item);
            }
            let Some(plan) = self.assign(net, order, &promised, i > 0, io) else {
                // 会做它的厂都不在了：等厂回来，或玩家撤单。后一张的料不够也先不动。
                break;
            };
            if i == 0 {
                self.watch(net, order, &plan, io);
            }
            for (item, n) in plan.uses {
                *promised.entry(item).or_default() += n;
            }
        }
    }

    /// 把一张总单拆给各厂；`promised` 是前面的单子要用的料。`spare` 是后一张：料不齐就不拆。
    fn assign(
        &mut self,
        net: &Net,
        order: &Order,
        promised: &BTreeMap<Item, u64>,
        spare: bool,
        io: &mut dyn Io,
    ) -> Option<Split> {
        let rest = order
            .qty
            .saturating_sub(order.made + self.in_work(order.item));
        let owed = |item: Item| promised.get(&item).copied().unwrap_or(0);
        let mut have = |item| {
            let all = io.stock(net.desk, item) + self.in_work(item);
            all.saturating_sub(owed(item))
        };
        let plan = split(order.item, rest, &net.floors, &mut have)?;
        // 工艺卡接得下的不算缺。
        for (&item, &n) in &plan.short {
            let all = plan.uses.get(&item).copied().unwrap_or(0) + owed(item);
            if !io.restock(net.desk, item, all) && !spare {
                *self.short.entry(item).or_default() += n;
            }
        }
        if spare && !plan.short.is_empty() {
            return None;
        }
        for task in &plan.tasks {
            let key = (net.floors[task.floor].terminal, task.item);
            let line = self.lines.entry(key).or_default();
            line.left += task.qty;
            line.ms += task.ms;
        }
        Some(plan)
    }

    /// 找出最慢的一环；它断了货就记下来备着。
    fn watch(&mut self, net: &Net, order: &Order, plan: &Split, io: &mut dyn Io) {
        // 一样慢时先管上游的。
        let slowest = plan
            .tasks
            .iter()
            .rev()
            .max_by_key(|t| t.ms)
            .map(|t| (net.floors[t.floor].terminal, t.item));
        self.slowest = slowest;
        // 最慢的一环断了货，下游就得干等：这种货记下来，以后闲时备着。
        if let Some((_, item)) = slowest.filter(|s| s.1 != order.item) {
            if order.kind == Kind::Own && io.stock(net.desk, item) == 0 {
                let used = plan.uses.get(&item).copied().unwrap_or(0);
                let kinds = MAX_RESERVES * if net.scheduled { 2 } else { 1 };
                self.remember(item, (used / 4).clamp(RESERVE.0, RESERVE.1), kinds);
                self.boosts += u32::from(!self.boosted);
                self.boosted = true;
            }
        }
    }

    fn remember(&mut self, item: Item, n: u64, kinds: usize) {
        let kept = self.reserves.entry(item).or_default();
        *kept = (*kept).max(n);
        while self.reserves.len() > kinds {
            // 挤掉备得最少的老货，不挤刚记下的。
            let others = self.reserves.iter().filter(|r| *r.0 != item);
            if let Some(&least) = others.min_by_key(|r| (r.1, r.0)).map(|r| r.0) {
                self.reserves.remove(&least);
            } else {
                break;
            }
        }
    }
}
