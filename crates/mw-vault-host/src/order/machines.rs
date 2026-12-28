//! 供料口后面的机器：订单的料送进工厂机器的输入格，产物从输出格收走。

use std::collections::BTreeSet;

use crate::order::{FINISHED_KEPT, JOB};
use crate::VaultNet;
use mw_factory_host::FactoryState as Factory;
use mw_items::{ItemId, ItemRegistry};
use mw_machine::{Block, MachineView, Status};
use mw_power::Wait;
use mw_vault::card::{Amount, Card, MachineId};
use mw_vault::dispatch::Endpoints;
use mw_vault::engine::Stall;
use mw_vault::job::State;
use mw_vault::media::Medium;
use mw_vault::vault::Stock;
use mw_vault_site::Providers;
use mw_world::{BlockAccess, BlockPos};

const AROUND: [[i32; 3]; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, 1],
    [0, 0, -1],
];

pub(crate) struct Machines<'a> {
    factory: Option<&'a mut Factory>,
    world: &'a dyn BlockAccess,
    providers: &'a Providers,
    items: &'a ItemRegistry,
    /// 被别的订单占着的机器。
    busy: BTreeSet<MachineId>,
}

/// 供料口挨着的第一台机器。
pub(crate) fn neighbor(factory: Option<&Factory>, at: BlockPos) -> Option<BlockPos> {
    let machines = &factory?.industry.shop.factory.machines;
    AROUND
        .iter()
        .map(|&d| at.offset(d))
        .find(|&p| machines.machine_at(p).is_some())
}

impl<'a> Machines<'a> {
    pub fn new(
        factory: Option<&'a mut Factory>,
        world: &'a dyn BlockAccess,
        providers: &'a Providers,
        items: &'a ItemRegistry,
        busy: BTreeSet<MachineId>,
    ) -> Self {
        Self {
            factory,
            world,
            providers,
            items,
            busy,
        }
    }

    /// 供料口还在且挨着机器时，机器的位置。区块没载入时当作不在。
    fn place(&self, machine: MachineId) -> Option<BlockPos> {
        let port = self.providers.position(machine)?;
        self.world.block(port)?;
        neighbor(self.factory.as_deref(), port)
    }
}

impl Machines<'_> {
    /// 库网用的物品编号换成工厂表里的编号。
    fn factory_item(&self, key: u32) -> Option<u32> {
        let items = self.items;
        if key as usize >= items.len() {
            return None;
        }
        let name = &items.get(ItemId(key)).key;
        Some(self.factory.as_ref()?.industry.items().id(name)?.0)
    }
}

impl Endpoints for Machines<'_> {
    /// 供料口拆掉、或旁边不再是机器，才算没了；区块没载入不算。
    fn exists(&self, machine: MachineId) -> bool {
        match self.providers.position(machine) {
            Some(port) => {
                self.world.block(port).is_none()
                    || neighbor(self.factory.as_deref(), port).is_some()
            }
            None => false,
        }
    }

    /// 按料自动做不出订单那条配方的机器，按这张卡的料和主产物点上配方。格里还有别的做法的料就等着。
    fn prepare(&mut self, machine: MachineId, card: &Card) -> Result<(), Stall> {
        let pos = self.place(machine).ok_or(Stall::Isolated)?;
        let ids = |v: &[Amount]| -> BTreeSet<u32> {
            v.iter().filter_map(|a| self.factory_item(a.key)).collect()
        };
        let (inputs, made) = (ids(&card.inputs), ids(&card.outputs[..1]));
        let amounts: Vec<(u32, u64)> = card
            .inputs
            .iter()
            .filter_map(|a| Some((self.factory_item(a.key)?, a.qty)))
            .collect();
        let factory = self.factory.as_deref_mut().ok_or(Stall::Isolated)?;
        let shop = &mut factory.industry.shop;
        let fits: Vec<_> = shop
            .recipes_at(pos)
            .into_iter()
            .filter(|r| {
                r.inputs.iter().map(|&(i, _)| i).collect::<BTreeSet<_>>() == inputs
                    && r.outputs.first().is_some_and(|(i, _)| made.contains(i))
            })
            .collect();
        // 同样的料和产物有几档做法时，取用量和卡上一致的那条。
        let exact = |r: &&mw_machine::Recipe| {
            let same = |&(i, n): &(u32, u32)| amounts.contains(&(i, u64::from(n)));
            r.inputs.iter().all(same)
        };
        let wanted = fits.iter().find(exact).or_else(|| fits.first());
        let Some(recipe) = wanted else {
            return Ok(());
        };
        if !shop.needs_choice_at(pos, recipe.id) {
            return Ok(());
        }
        let held = shop.read_machine(pos, |m| (m.recipe_choice(), !m.input.items().is_empty()));
        match held {
            Some((choice, _)) if choice == Some(recipe.id) => Ok(()),
            Some((_, true)) => Err(Stall::Busy),
            _ => shop
                .set_recipe_choice(pos, Some(recipe.id))
                .map_err(|_| Stall::Isolated),
        }
    }

    fn feed(&mut self, machine: MachineId, inputs: &[Amount]) -> Result<(), Stall> {
        if self.busy.contains(&machine) {
            return Err(Stall::Busy);
        }
        let pos = self.place(machine).ok_or(Stall::Isolated)?;
        let list: Vec<(u32, u32)> = inputs
            .iter()
            .map(|a| {
                let n = u32::try_from(a.qty).ok()?;
                let item = (a.medium == Medium::Item).then(|| self.factory_item(a.key))?;
                Some((item?, n))
            })
            .collect::<Option<_>>()
            .ok_or(Stall::Isolated)?;
        let factory = self.factory.as_deref_mut().ok_or(Stall::Isolated)?;
        factory
            .industry
            .with_machine(pos, |m| {
                if list.iter().any(|&(k, n)| m.input.space(k) < n) {
                    return Err(Stall::OutputFull);
                }
                for &(k, n) in &list {
                    m.input.insert(k, n);
                }
                Ok(())
            })
            .ok_or(Stall::Isolated)?
    }

    fn collect(&mut self, machine: MachineId, want: Amount) -> u64 {
        let item = (want.medium == Medium::Item)
            .then(|| self.factory_item(want.key))
            .flatten();
        let (Some(pos), Some(item)) = (self.place(machine), item) else {
            return 0;
        };
        let n = u32::try_from(want.qty).unwrap_or(u32::MAX);
        self.factory
            .as_deref_mut()
            .and_then(|f| f.industry.with_machine(pos, |m| m.output.extract(item, n)))
            .map_or(0, u64::from)
    }

    fn stalled(&self, machine: MachineId) -> Option<Stall> {
        let pos = self.place(machine)?;
        let factory = &self.factory.as_ref()?.industry.shop.factory;
        let id = factory.machines.machine_at(pos)?;
        match factory.plant.machine(id).status() {
            Status::Paused(Wait::None) | Status::Running => None,
            Status::Paused(_) => Some(Stall::NoPower),
            Status::Idle(Block::OutputFull(_)) => Some(Stall::OutputFull),
            Status::Idle(_) => None,
        }
    }
}

impl VaultNet {
    /// 下一张订单会用的号；下单前后比较就知道刚下的是哪张。
    pub fn next_order_id(&self) -> u64 {
        self.orders.next_id
    }

    /// 取走做完的订单号。
    pub fn take_finished_orders(&mut self) -> Vec<u64> {
        std::mem::take(&mut self.orders.finished)
    }

    /// 全部订单按游戏时间走一步：推进引擎、送料收料、把放不下的再试一次。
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
        if self.orders.list.is_empty() {
            return;
        }
        let mut orders = std::mem::take(&mut self.orders);
        let providers = self.providers.clone();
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
            let running = o.engine.job(JOB).is_some_and(|j| j.state == State::Running);
            o.engine.advance(o.engine.now_ms() + dt_ms, &mut stock);
            let mine: BTreeSet<MachineId> = o.dispatch.holding(&o.engine).collect();
            let others = busy.difference(&mine).copied().collect();
            let mut ends = Machines::new(factory.as_deref_mut(), world, &providers, items, others);
            o.dispatch.tick(&mut o.engine, &mut ends, &mut stock);
            busy.extend(o.dispatch.holding(&o.engine));
            if running && o.engine.job(JOB).is_none_or(|j| j.state == State::Done) {
                orders.finished.push(o.id);
            }
        }
        let extra = orders.finished.len().saturating_sub(FINISHED_KEPT);
        orders.finished.drain(..extra);
        self.orders = orders;
    }
}

fn retry_overflow(
    overflow: &mut std::collections::BTreeMap<(Medium, u32), u64>,
    stock: &mut dyn Stock,
) {
    overflow.retain(|&(m, k), n| {
        *n = stock.insert(m, k, *n).rest;
        *n > 0
    });
}

#[cfg(test)]
mod tests;
