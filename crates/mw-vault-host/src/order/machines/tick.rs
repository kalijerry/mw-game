//! 供料口订单按游戏时间推进：分单到多台并行机器、送料收料、回收未写明副产物/容器。

use std::collections::{BTreeMap, BTreeSet};

use super::{machine_id, machine_pools, Machines};
use crate::order::{FINISHED_KEPT, JOB};
use crate::VaultNet;
use mw_factory_host::FactoryState as Factory;
use mw_items::ItemRegistry;
use mw_vault::card::MachineId;
use mw_vault::dispatch::Endpoints;
use mw_vault::job::State;
use mw_vault::media::Medium;
use mw_vault::vault::Stock;
use mw_world::BlockAccess;

impl VaultNet {
    /// 下一张订单会用的号；下单前后比较就知道刚下的是哪张。
    pub fn next_order_id(&self) -> u64 {
        self.orders.next_id
    }

    /// 取走做完的订单号。
    pub fn take_finished_orders(&mut self) -> Vec<u64> {
        std::mem::take(&mut self.orders.finished)
    }

    /// 全部订单按游戏时间走一步：推进引擎、并行分单、送料收料、回收副产物、把放不下的再试一次。
    pub fn tick_orders(
        &mut self,
        mut factory: Option<&mut Factory>,
        world: &dyn BlockAccess,
        items: &ItemRegistry,
        dt_ms: u64,
    ) {
        if let Some(factory) = factory.as_deref_mut() {
            for want in factory.take_restocks() {
                self.top_up(&want, items, Some(factory));
            }
        }
        self.tick_keeps(dt_ms, items, factory.as_deref());
        if let Some(factory) = factory.as_deref_mut() {
            self.tick_works(factory, items, dt_ms);
        }
        self.tick_compute(dt_ms);
        if let Some(factory) = factory.as_deref_mut() {
            self.tick_machine_ports(factory, world, dt_ms);
        }
        if self.orders.list.is_empty() && self.orders.reclaim.is_empty() {
            return;
        }
        let mut orders = std::mem::take(&mut self.orders);
        let providers = self.providers.clone();
        let blocking_ports = std::mem::take(&mut self.blocking_feed_ports);
        let mut busy: BTreeSet<MachineId> = orders
            .list
            .iter()
            .flat_map(|o| o.dispatch.holding(&o.engine))
            .collect();
        for o in &mut orders.list {
            let live = o.live();
            // 还在排队的订单不走时间。
            let waiting = live && !self.compute.granted(o.id);
            if !live && o.engine.overflow.is_empty() {
                continue;
            }
            let Some(mut stock) = self.stock(o.term) else {
                continue;
            };
            retry_overflow(&mut o.engine.overflow, &mut stock);
            if waiting {
                continue;
            }
            let mine: BTreeSet<MachineId> = o.dispatch.holding(&o.engine).collect();
            let others: BTreeSet<MachineId> = busy.difference(&mine).copied().collect();
            let others_machines: BTreeSet<usize> = others
                .iter()
                .filter_map(|&m| machine_id(&providers, factory.as_deref(), m))
                .collect();
            o.engine.set_machine_pools(machine_pools(
                &providers,
                factory.as_deref(),
                &others_machines,
            ));
            let running = o.engine.job(JOB).is_some_and(|j| j.state == State::Running);
            o.engine.advance(o.engine.now_ms() + dt_ms, &mut stock);
            let mut ends = Machines::new(factory.as_deref_mut(), world, &providers, items, others)
                .with_blocking_ports(&blocking_ports);
            o.dispatch.tick(&mut o.engine, &mut ends, &mut stock);
            for m in o.dispatch.take_reclaim() {
                orders.reclaim.insert(m, o.term);
            }
            for m in &mine {
                busy.remove(m);
            }
            busy.extend(o.dispatch.holding(&o.engine));
            if running && o.engine.job(JOB).is_none_or(|j| j.state == State::Done) {
                orders.finished.push(o.id);
            }
        }
        // 已完工但上一轮库网满没收完的副产物/容器，机器空闲时继续尝试收回。
        let pending = std::mem::take(&mut orders.reclaim);
        let busy_machines: BTreeSet<usize> = busy
            .iter()
            .filter_map(|&m| machine_id(&providers, factory.as_deref(), m))
            .collect();
        let empty = BTreeMap::new();
        for (machine, term) in pending {
            let mid = machine_id(&providers, factory.as_deref(), machine);
            if busy.contains(&machine) || mid.is_some_and(|id| busy_machines.contains(&id)) {
                orders.reclaim.insert(machine, term);
                continue;
            }
            let Some(mut stock) = self.stock(term) else {
                orders.reclaim.insert(machine, term);
                continue;
            };
            let mut ends = Machines::new(
                factory.as_deref_mut(),
                world,
                &providers,
                items,
                BTreeSet::new(),
            );
            if ends.reclaim(machine, &empty, &mut stock) {
                orders.reclaim.insert(machine, term);
            }
        }
        let extra = orders.finished.len().saturating_sub(FINISHED_KEPT);
        orders.finished.drain(..extra);
        self.orders = orders;
        self.blocking_feed_ports = blocking_ports;
    }
}

fn retry_overflow(overflow: &mut BTreeMap<(Medium, u32), u64>, stock: &mut dyn Stock) {
    overflow.retain(|&(m, k), n| {
        *n = stock.insert(m, k, *n).rest;
        *n > 0
    });
}
