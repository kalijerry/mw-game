//! 送料：每座厂一次领够做一小段时间的料，最慢的一环先挑、领双份。

use std::collections::BTreeMap;

use mw_world::BlockPos;

use crate::desk::{Desk, LineKey};
use crate::order::Io;
use crate::site::Net;
use crate::{Floor, Item};

/// 一次给一座厂送够做多久的料，毫秒；最慢的一环送双份，算好了排产时各多一份。
const LOT_MS: u64 = 20_000;

/// 厂务口从库网领出来、进料口还没收下的料。
pub(crate) type Held = BTreeMap<BlockPos, BTreeMap<Item, u64>>;

impl Desk {
    /// 最慢的一环先挑料，其余按还要做多久排。
    pub(crate) fn feed(&mut self, net: &Net, held: &mut Held, io: &mut dyn Io) {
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
            let lots = if Some(key) == slowest { 2 } else { 1 } + u64::from(net.scheduled);
            let lot = lot(line.left, line.ms);
            if line.in_work >= lot * lots {
                line.waiting = false;
                continue;
            }
            // 料不够一整份时减半再试，有多少先做多少。
            let sizes = std::iter::successors(Some(lot), |n| (*n > 1).then_some(n / 2));
            let fed = sizes.into_iter().find(|&n| {
                let load = floor.load(key.1, n);
                load.is_some_and(|l| draw(floor, &l.inputs, held, io))
            });
            line.waiting = fed.is_none();
            if let Some(lot) = fed {
                line.ms -= line.ms * lot / line.left;
                line.left -= lot;
                line.in_work += lot;
                line.quiet_ms = 0;
            }
        }
    }
}

/// 替 `floor` 领一份料，记在手上最空的那个厂务口。
fn draw(floor: &Floor, goods: &BTreeMap<Item, u64>, held: &mut Held, io: &mut dyn Io) -> bool {
    let load = |g: &&BlockPos| held.get(g).map_or(0, |h| h.values().sum::<u64>());
    let Some(&gate) = floor.feeds.iter().min_by_key(load) else {
        return false;
    };
    if !io.take(gate, goods) {
        return false;
    }
    let hands = held.entry(gate).or_default();
    for (&item, &n) in goods {
        *hands.entry(item).or_default() += n;
    }
    true
}

/// 一次送几件的料：够做 [`LOT_MS`]，至少一件。
fn lot(left: u64, ms: u64) -> u64 {
    let n = u128::from(left) * u128::from(LOT_MS) / u128::from(ms.max(1));
    (n as u64).clamp(1, left)
}
