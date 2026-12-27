//! 电网客户端：每个游戏整秒结算一次梯级，把电放进机组缓冲。

use mw_power::{rated_power, Grid, LoadReq, Power, PowerClient};
use mw_river::{step_cascade, Reservoir};
use mw_world::{delta, BlockPos};
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

/// 每台机组每秒过水量。
pub(super) const WATER_PER_UNIT: u64 = 20;
/// 下游站的最远水平距离。
const REACH: i64 = 96;

/// 机组缓冲容量：一秒的额定量，毫单位。
pub(super) fn buffer_mu(tier: u8) -> u64 {
    rated_power(tier) * 1000
}

#[derive(Clone)]
pub(super) struct Row {
    pub dam: Reservoir,
    /// 天然来水的全年平均每秒量。
    pub mean: u64,
    /// 在运机组：(电源编号, 档位)。
    pub turbines: Vec<(usize, u8)>,
}

#[derive(Default)]
pub(super) struct Book {
    pub rows: BTreeMap<BlockPos, Row>,
    /// 已经结算到的游戏秒。
    pub second: u64,
}

/// 全部站点，宿主与电网客户端共用。
#[derive(Clone, Default)]
pub(super) struct Rows(pub Arc<RwLock<Book>>);

/// `to` 是否在 `from` 的下游。
fn below(from: BlockPos, to: BlockPos) -> bool {
    let near = |a, b| i64::from(delta(a, b)).abs() <= REACH;
    to.y < from.y && near(to.x, from.x) && near(to.z, from.z)
}

fn settle(book: &mut Book, grid: &mut Grid, second: u64) {
    // 只有成形的站参与；上游在前。
    let mut live: Vec<BlockPos> = book
        .rows
        .iter()
        .filter(|(_, r)| !r.turbines.is_empty())
        .map(|(&p, _)| p)
        .collect();
    live.sort_by_key(|p| (std::cmp::Reverse(p.y), *p));
    let down: Vec<Option<usize>> = (0..live.len())
        .map(|i| (i + 1..live.len()).find(|&j| below(live[i], live[j])))
        .collect();
    let mut dams = Vec::new();
    let (mut mean, mut demand) = (Vec::new(), Vec::new());
    for p in &live {
        let row = &book.rows[p];
        dams.push(row.dam);
        mean.push(row.mean);
        let gap: u64 = row
            .turbines
            .iter()
            .map(|&(i, t)| buffer_mu(t).saturating_sub(grid.fuel(i)))
            .sum();
        demand.push(gap / 1000);
    }
    let steps = step_cascade(&mut dams, &down, &mean, second, &demand);
    for ((p, mut dam), step) in live.into_iter().zip(dams).zip(steps) {
        let Some(row) = book.rows.get_mut(&p) else {
            continue;
        };
        dam.silt = 0;
        row.dam = dam;
        let mut left = step.power * 1000;
        for &(i, t) in &row.turbines {
            let add = buffer_mu(t).saturating_sub(grid.fuel(i)).min(left);
            if add > 0 {
                grid.add_fuel(i, add);
                left -= add;
            }
        }
    }
}

impl PowerClient for Rows {
    fn refuel(&mut self, grid: &mut Grid, now_ms: u64) {
        let mut book = self.0.write().unwrap_or_else(|e| e.into_inner());
        let now = now_ms / 1000;
        while book.second < now {
            let second = book.second;
            settle(&mut book, grid, second);
            book.second = second + 1;
        }
    }

    fn requests(&self, _now_ms: u64) -> Vec<LoadReq> {
        Vec::new()
    }

    fn next_event_ms(&self, now_ms: u64) -> Option<u64> {
        let book = self.0.read().unwrap_or_else(|e| e.into_inner());
        book.rows
            .values()
            .any(|r| !r.turbines.is_empty())
            .then(|| (now_ms / 1000 + 1) * 1000)
    }

    fn step(&mut self, _now_ms: u64, _granted: &[Power]) {}
}
