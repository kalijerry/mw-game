//! 全厂统筹在库网这一侧：认出每张网里的统筹台和厂房，替它们取料、收货、请工艺卡补料。

use std::collections::BTreeMap;

use mw_factory_host::{FactoryState, Restock};
use mw_items::ItemRegistry;
use mw_mod_vault::Network;
use mw_vault::media::Medium;
use mw_vault::vault::Stock;
use mw_works::{Block, Io, Item, Net};
use mw_world::BlockPos;

use crate::VaultNet;

struct Hands<'a> {
    net: &'a mut VaultNet,
    factory: &'a mut FactoryState,
    items: &'a ItemRegistry,
}

impl Hands<'_> {
    fn network(&mut self) -> &mut Network {
        &mut self.net.network
    }
}

impl Io for Hands<'_> {
    fn stock(&mut self, at: BlockPos, item: Item) -> u64 {
        let stock = self.network().stock(at);
        stock.map_or(0, |s| s.total(Medium::Item, item))
    }

    fn take(&mut self, at: BlockPos, goods: &BTreeMap<Item, u64>) -> bool {
        self.net.draw_all(at, goods)
    }

    fn give(&mut self, at: BlockPos, item: Item, n: u64) -> u64 {
        let put = self.network().put(at, Medium::Item, item, n);
        put.and_then(Result::ok).unwrap_or(0)
    }

    fn fill(&mut self, gate: BlockPos, item: Item, n: u64) -> u64 {
        let mut left = n;
        for port in self.factory.works_ports(gate, true) {
            let want = u32::try_from(left).unwrap_or(u32::MAX);
            let put = self.factory.industry.with_machine(port, |m| {
                m.input.insert(item, want.min(m.input.space(item)))
            });
            left -= u64::from(put.unwrap_or(0));
        }
        n - left
    }

    fn collect(&mut self, gate: BlockPos) -> Vec<(Item, u64)> {
        let mut out = Vec::new();
        for port in self.factory.works_ports(gate, false) {
            let held = self
                .factory
                .industry
                .with_machine(port, |m| m.output.stock().collect::<Vec<_>>());
            for (item, n) in held.unwrap_or_default() {
                let put = self.give(gate, item, u64::from(n));
                let taken = u32::try_from(put).unwrap_or(n);
                if taken > 0 {
                    self.factory
                        .industry
                        .with_machine(port, |m| m.output.extract(item, taken));
                    out.push((item, put));
                }
            }
        }
        out
    }

    fn restock(&mut self, at: BlockPos, item: Item, target: u64) -> bool {
        let want = Restock {
            cells: vec![at],
            item,
            target,
        };
        self.net.top_up(&want, self.items, Some(self.factory))
    }
}

impl VaultNet {
    /// 从 `at` 所在网络一次取齐 `goods`；差一件都不动。
    pub(crate) fn draw_all(&mut self, at: BlockPos, goods: &BTreeMap<Item, u64>) -> bool {
        let Some(stock) = self.network.stock(at) else {
            return false;
        };
        if goods
            .iter()
            .any(|(&i, &n)| stock.total(Medium::Item, i) < n)
        {
            return false;
        }
        for (&item, &n) in goods {
            self.network.take(at, Medium::Item, item, n, n);
        }
        true
    }

    /// 每张网里管事的统筹台：几台在同一张网里时位置最小的那台管。
    pub(crate) fn lead_desks(&self, factory: &mut FactoryState) -> Vec<BlockPos> {
        let mut leads: Vec<BlockPos> = Vec::new();
        for desk in factory.works_mut().all(Block::Desk) {
            let alone = !leads.iter().any(|&l| self.same_net(l, desk));
            if alone && self.site().net_of(desk).is_some() {
                leads.push(desk);
            }
        }
        leads
    }

    /// 统筹台按游戏时间走。
    pub(crate) fn tick_works(
        &mut self,
        factory: &mut FactoryState,
        items: &ItemRegistry,
        dt_ms: u64,
    ) {
        for _ in 0..factory.works_mut().due(dt_ms) {
            self.works_second(factory, items);
        }
    }

    fn works_second(&mut self, factory: &mut FactoryState, items: &ItemRegistry) {
        let leads = self.lead_desks(factory);
        for (at, goods) in std::mem::take(&mut self.supply.landed) {
            if let Some(&desk) = leads.iter().find(|&&d| self.same_net(d, at)) {
                factory.works_mut().landed(desk, &goods);
            }
        }
        let floors = factory.works_floors();
        let scheduled = factory.scheduled();
        let nets: Vec<Net> = (leads.iter())
            .map(|&desk| {
                let mine = floors.iter().cloned().filter_map(|mut floor| {
                    floor.feeds.retain(|&g| self.same_net(desk, g));
                    floor.takes.retain(|&g| self.same_net(desk, g));
                    (!floor.feeds.is_empty() || !floor.takes.is_empty()).then_some(floor)
                });
                Net {
                    desk,
                    floors: mine.collect(),
                    scheduled,
                }
            })
            .collect();
        // 拆掉或断网的打包器不再惦记；接回来时服务端会重给。
        let mut asks = std::mem::take(&mut self.supply.asks);
        asks.retain(|&packer, _| self.is_depot(packer));
        self.supply.asks = asks;
        let packers = self.supply.asks.keys().copied();
        let mut owner = BTreeMap::new();
        let mut alone = Vec::new();
        for packer in packers {
            match leads.iter().find(|&&d| self.same_net(d, packer)) {
                Some(&desk) => {
                    owner.insert(packer, desk);
                }
                None => alone.push(packer),
            }
        }
        // 借出来推进：取料收货时还要动工厂里的机器。
        let mut works = std::mem::take(factory.works_mut());
        works.set_asks(self.supply.asks.clone());
        let mut hands = Hands {
            net: self,
            factory,
            items,
        };
        works.tick(&nets, &owner, &mut hands);
        // 网里没有统筹台时，别的维度要的货直接交给工艺卡。
        for packer in alone {
            let asks = hands.net.supply.asks.get(&packer).cloned();
            for (item, n) in asks.into_iter().flatten() {
                hands.restock(packer, item, n);
            }
        }
        *factory.works_mut() = works;
    }
}
