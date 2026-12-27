//! 按游戏时间推进全部统筹台，以及厂务口往进料口塞料。

use std::collections::{BTreeMap, BTreeSet};

use mw_world::BlockPos;

use crate::order::Io;
use crate::site::Net;
use crate::{Item, Works};

impl Works {
    /// 过 `ms` 毫秒，返回凑满了几秒；宿主接着用 [`Works::tick`] 一秒一秒走。
    /// 一台统筹设备都没有时为 0。
    pub fn due(&mut self, ms: u64) -> u64 {
        self.carry_ms += ms;
        let seconds = self.carry_ms / 1_000;
        self.carry_ms %= 1_000;
        if self.placed.is_empty() && self.held.is_empty() {
            return 0;
        }
        seconds
    }

    /// 取走拆掉的厂务口掉出来的料。
    pub fn take_spilled(&mut self) -> Vec<(BlockPos, BTreeMap<Item, u64>)> {
        std::mem::take(&mut self.spilled)
    }

    /// 走一秒。`nets` 里每张库网只列一张管事的统筹台；`feeds` 说每台打包器归哪张统筹台。
    /// 没通电的台子停下，份额留着。
    pub fn tick(&mut self, nets: &[Net], feeds: &BTreeMap<BlockPos, BlockPos>, io: &mut dyn Io) {
        let lead: BTreeSet<BlockPos> = nets.iter().map(|n| n.desk).collect();
        self.spare = self.desks.keys().copied().collect();
        self.spare.retain(|d| !lead.contains(d));
        for net in nets {
            if !self.placed.get(&net.desk).is_some_and(|p| p.powered) {
                continue;
            }
            let mut asks: BTreeMap<Item, u64> = BTreeMap::new();
            let mine = feeds.iter().filter(|(_, d)| **d == net.desk);
            for wants in mine.filter_map(|(packer, _)| self.asks.get(packer)) {
                for (&item, &n) in wants {
                    *asks.entry(item).or_default() += n;
                }
            }
            if let Some(desk) = self.desks.get_mut(&net.desk) {
                desk.tick(net, &asks, &mut self.held, io);
            }
        }
        self.pump(nets, io);
    }

    /// 厂务口把手上的料塞进进料口；旁边的厂房不归统筹台管了就放回库网。
    fn pump(&mut self, nets: &[Net], io: &mut dyn Io) {
        let floors = nets.iter().flat_map(|n| &n.floors);
        let live: BTreeSet<BlockPos> = floors.flat_map(|f| f.feeds.iter().copied()).collect();
        for (&gate, goods) in &mut self.held {
            for (&item, n) in goods.iter_mut() {
                *n -= match live.contains(&gate) {
                    true => io.fill(gate, item, *n),
                    false => io.give(gate, item, *n),
                };
            }
            goods.retain(|_, n| *n > 0);
        }
        self.held.retain(|_, goods| !goods.is_empty());
    }

    /// 取走上次以来做完的玩家总单数和补产次数，给任务书记账。
    pub fn take_milestones(&mut self) -> (u32, u32) {
        let mut out = (0, 0);
        for desk in self.desks.values_mut() {
            out.0 += std::mem::take(&mut desk.finished);
            out.1 += std::mem::take(&mut desk.boosts);
        }
        out
    }
}
