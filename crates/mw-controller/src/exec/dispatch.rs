//! 条件判断和只有调度控制器能用的语句。

use super::Run;
use crate::Status;
use mw_filter::Rule;
use mw_logistics::ItemId;
use mw_program::{Check, Stall, Test};
use mw_world::BlockPos;
use std::collections::BTreeMap;

impl Run<'_> {
    /// 这些名字指向的方块，按名字出现顺序、同名按坐标。
    fn named(&self, names: &[String]) -> Vec<BlockPos> {
        let mut out = Vec::new();
        for name in names {
            for (&pos, label) in self.labels {
                if label == name && !out.contains(&pos) {
                    out.push(pos);
                }
            }
        }
        out
    }

    pub(super) fn holds(&mut self, check: &Check) -> bool {
        match check {
            Check::Stock {
                labels,
                filter,
                test,
                n,
            } => {
                let stores = self.stores(labels);
                let sets = self.sets;
                let have = sets
                    .get(&filter.encode())
                    .map_or(0, |set| self.count(&stores, set));
                compare(*test, have, u64::from(*n))
            }
            Check::Stalled { labels, why } => self.named(labels).into_iter().any(|pos| {
                self.spend();
                self.site.status(pos).is_some_and(|s| stalled(&s, *why))
            }),
            Check::Signal { test, level } => {
                compare(*test, u64::from(self.site.signal()), u64::from(*level))
            }
        }
    }

    pub(super) fn feed(&mut self, names: &[String]) {
        let mut need: BTreeMap<ItemId, u64> = BTreeMap::new();
        for pos in self.named(names) {
            self.spend();
            if let Some(Status::Missing(short)) = self.site.status(pos) {
                for (item, count) in short {
                    *need.entry(item).or_default() += u64::from(count);
                }
            }
        }
        for (item, count) in need {
            self.spend();
            self.site.restock(item, count);
        }
    }

    pub(super) fn switch(&mut self, names: &[String], on: bool) {
        for pos in self.named(names) {
            self.spend();
            if on {
                self.stopped.remove(&pos);
            } else if self.site.status(pos).is_some() {
                self.stopped.insert(pos);
            }
        }
    }

    pub(super) fn restock(&mut self, item: &Rule, upto: u32) {
        let sets = self.sets;
        // 一个物品键只对应一种物品。
        if let Some(&item) = sets.get(&item.encode()).and_then(|s| s.first()) {
            self.spend();
            self.site.restock(item, u64::from(upto));
        }
    }
}

fn compare(test: Test, have: u64, n: u64) -> bool {
    match test {
        Test::Less => have < n,
        Test::AtLeast => have >= n,
    }
}

fn stalled(status: &Status, why: Stall) -> bool {
    match why {
        Stall::Any => !matches!(status, Status::Running),
        Stall::Missing => matches!(status, Status::Missing(_)),
        Stall::NoPower => matches!(status, Status::NoPower),
        Stall::Blocked => matches!(status, Status::Blocked),
    }
}
