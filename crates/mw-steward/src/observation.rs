//! 基地观测事件与用于条件求值的最新状态快照。

use crate::Cond;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// 外部提交给引擎的单条基地状态观测事件。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Observation {
    /// 更新指定物品的当前库存数量。
    Stock {
        /// 物品 ID。
        item: String,
        /// 当前库存数量。
        amount: u64,
    },
    /// 更新基地供电状态。
    Power {
        /// 是否处于断电状态。
        lost: bool,
    },
    /// 更新指定物品仓储的满仓标记。
    StoreFull {
        /// 物品 ID。
        item: String,
        /// 是否已满仓。
        full: bool,
    },
    /// 更新指定订单的逾期标记。
    OrderLate {
        /// 订单 ID。
        order: u64,
        /// 是否已逾期。
        late: bool,
    },
    /// 更新指定设备的缺料标记。
    Starved {
        /// 设备 ID。
        machine: u64,
        /// 是否处于缺料状态。
        starved: bool,
    },
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Snapshot {
    stock: BTreeMap<String, u64>,
    lost: bool,
    full: BTreeSet<String>,
    late: BTreeSet<u64>,
    starved: BTreeSet<u64>,
}

fn set<T: Ord>(items: &mut BTreeSet<T>, item: T, active: bool) {
    if active {
        items.insert(item);
    } else {
        items.remove(&item);
    }
}

impl Snapshot {
    pub fn apply(&mut self, obs: Observation) {
        match obs {
            Observation::Stock { item, amount } => {
                self.stock.insert(item, amount);
            }
            Observation::Power { lost } => self.lost = lost,
            Observation::StoreFull { item, full } => set(&mut self.full, item, full),
            Observation::OrderLate { order, late } => set(&mut self.late, order, late),
            Observation::Starved { machine, starved } => set(&mut self.starved, machine, starved),
        }
    }

    pub fn holds(&self, cond: &Cond) -> bool {
        match cond {
            Cond::StockBelow { item, n } => self.stock.get(item).is_some_and(|amount| amount < n),
            Cond::StockAbove { item, n } => self.stock.get(item).is_some_and(|amount| amount > n),
            Cond::PowerLost => self.lost,
            Cond::StoreFull { item } => self.full.contains(item),
            Cond::OrderLate { order } => self.late.contains(order),
            Cond::Starved { machine } => self.starved.contains(machine),
        }
    }
}
