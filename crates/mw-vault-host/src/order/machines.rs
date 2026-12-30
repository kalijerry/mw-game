//! 供料口后面的机器：订单的料（含流体）整批送进工厂机器，产物及未写明副产物/容器全部收回库网。

mod blocking;
mod fluids;
mod pool;
mod tick;

use std::collections::{BTreeMap, BTreeSet};

use self::fluids::{
    collect_fluid, machine_has_inputs, plan_fluids, recipe_exact_inputs, recipe_fits_inputs,
    reclaim_machine, split_machine_id, sum_amounts,
};
pub(crate) use self::pool::{machine_id, machine_pools, machine_pos, neighbor};
use mw_factory_host::FactoryState as Factory;
use mw_items::{ItemId, ItemRegistry};
use mw_machine::{Block, MachineView, Status};
use mw_power::Wait;
use mw_vault::card::{Amount, Card, MachineId};
use mw_vault::dispatch::Endpoints;
use mw_vault::engine::Stall;
use mw_vault::media::Medium;
use mw_vault::vault::Stock;
use mw_vault_site::Providers;
use mw_world::{BlockAccess, BlockPos};

pub(crate) struct Machines<'a> {
    factory: Option<&'a mut Factory>,
    world: &'a dyn BlockAccess,
    providers: &'a Providers,
    items: &'a ItemRegistry,
    /// 被别的订单占着的机器编号与对应的工厂物理机器编号（挡住多供料口贴同一台机器或多格机器混单）。
    busy: BTreeSet<MachineId>,
    busy_machines: BTreeSet<usize>,
    blocking_ports: Option<&'a BTreeSet<BlockPos>>,
}

impl<'a> Machines<'a> {
    pub fn new(
        factory: Option<&'a mut Factory>,
        world: &'a dyn BlockAccess,
        providers: &'a Providers,
        items: &'a ItemRegistry,
        busy: BTreeSet<MachineId>,
    ) -> Self {
        let busy_machines = busy
            .iter()
            .filter_map(|&m| machine_id(providers, factory.as_deref(), m))
            .collect();
        Self {
            factory,
            world,
            providers,
            items,
            busy,
            busy_machines,
            blocking_ports: None,
        }
    }

    fn with_blocking_ports(mut self, ports: &'a BTreeSet<BlockPos>) -> Self {
        self.blocking_ports = Some(ports);
        self
    }

    /// 供料口还在且挨着机器时，机器的位置。区块没载入时当作不在。
    fn place(&self, machine: MachineId) -> Option<BlockPos> {
        let (port_id, _) = split_machine_id(machine);
        let port = self.providers.position(port_id)?;
        self.world.block(port)?;
        machine_pos(self.providers, self.factory.as_deref(), machine)
    }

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
    /// 供料口拆掉、或对应槽位不再是机器，才算没了；区块没载入不算。
    fn exists(&self, machine: MachineId) -> bool {
        let (port_id, _) = split_machine_id(machine);
        match self.providers.position(port_id) {
            Some(port) => {
                self.world.block(port).is_none()
                    || machine_pos(self.providers, self.factory.as_deref(), machine).is_some()
            }
            None => false,
        }
    }

    /// 按料自动做不出订单那条配方的机器，按这张卡的物品和流体输入及主产物点上配方。
    fn prepare(&mut self, machine: MachineId, card: &Card) -> Result<(), Stall> {
        let pos = self.place(machine).ok_or(Stall::Isolated)?;
        if self.busy.contains(&machine) {
            return Err(Stall::Busy);
        }
        if self
            .factory
            .as_ref()
            .and_then(|f| f.industry.shop.factory.machines.machine_at(pos))
            .is_some_and(|id| self.busy_machines.contains(&id))
        {
            return Err(Stall::Busy);
        }
        self.check_feed_blocking(machine, pos, card.id)?;
        let item_in = sum_amounts(
            card.inputs
                .iter()
                .filter(|a| a.medium == Medium::Item)
                .filter_map(|a| Some((self.factory_item(a.key)?, a.qty))),
        );
        let fluid_in = sum_amounts(
            card.inputs
                .iter()
                .filter(|a| a.medium == Medium::Fluid)
                .map(|a| (a.key, a.qty)),
        );
        let primary = card.outputs.first().copied().ok_or(Stall::Isolated)?;
        let primary_item = (primary.medium == Medium::Item)
            .then(|| self.factory_item(primary.key))
            .flatten();
        let factory = self.factory.as_deref_mut().ok_or(Stall::Isolated)?;
        let shop = &mut factory.industry.shop;
        let fits: Vec<_> = shop
            .recipes_at(pos)
            .into_iter()
            .filter(|r| {
                let out_ok = match primary.medium {
                    Medium::Item => r.outputs.first().map(|&(i, _)| i) == primary_item,
                    Medium::Fluid => r
                        .fluids
                        .outputs
                        .first()
                        .is_some_and(|&(f, _)| f == primary.key),
                };
                out_ok && recipe_fits_inputs(r, &item_in, &fluid_in)
            })
            .collect();
        let wanted = fits
            .iter()
            .find(|r| recipe_exact_inputs(r, &item_in, &fluid_in))
            .or_else(|| fits.first());
        let Some(recipe) = wanted else {
            return Ok(());
        };
        if !shop.needs_choice_at(pos, recipe.id) {
            return Ok(());
        }
        let held = shop.read_machine(pos, |m| (m.recipe_choice(), machine_has_inputs(m)));
        match held {
            Some((choice, _)) if choice == Some(recipe.id) => Ok(()),
            Some((_, true)) => Err(Stall::Busy),
            _ => shop
                .set_recipe_choice(pos, Some(recipe.id))
                .map_err(|_| Stall::Isolated),
        }
    }

    fn feed(&mut self, machine: MachineId, inputs: &[Amount]) -> Result<(), Stall> {
        let pos = self.place(machine).ok_or(Stall::Isolated)?;
        if self.busy.contains(&machine) {
            return Err(Stall::Busy);
        }
        let mut items_in = Vec::new();
        let mut fluids_in = Vec::new();
        for a in inputs {
            let n = u32::try_from(a.qty).map_err(|_| Stall::Isolated)?;
            match a.medium {
                Medium::Item => {
                    let item = self.factory_item(a.key).ok_or(Stall::Isolated)?;
                    items_in.push((item, n));
                }
                Medium::Fluid => {
                    let ok = self
                        .factory
                        .as_ref()
                        .and_then(|f| f.industry.fluid_key(a.key))
                        .is_some();
                    if !ok {
                        return Err(Stall::Isolated);
                    }
                    fluids_in.push((a.key, n));
                }
            }
        }
        let factory = self.factory.as_deref_mut().ok_or(Stall::Isolated)?;
        let shop = &mut factory.industry.shop;
        let recipes = shop.recipes_at(pos);
        let id = shop
            .factory
            .machines
            .machine_at(pos)
            .ok_or(Stall::Isolated)?;
        if self.busy_machines.contains(&id) {
            return Err(Stall::Busy);
        }
        let mut m = shop.factory.plant.machine_mut(id);
        let tank_plan = plan_fluids(&m, &recipes, &fluids_in)?;
        if items_in.iter().any(|&(k, n)| m.input.space(k) < n) {
            return Err(Stall::OutputFull);
        }
        for &(k, n) in &items_in {
            m.input.insert(k, n);
        }
        for (slot, fid, ml) in tank_plan {
            let _ = m.tanks_in[slot]
                .write()
                .unwrap_or_else(|e| e.into_inner())
                .fill(fid, ml);
        }
        Ok(())
    }

    fn collect(&mut self, machine: MachineId, want: Amount) -> u64 {
        let Some(pos) = self.place(machine) else {
            return 0;
        };
        match want.medium {
            Medium::Item => {
                let Some(item) = self.factory_item(want.key) else {
                    return 0;
                };
                let n = u32::try_from(want.qty).unwrap_or(u32::MAX);
                self.factory
                    .as_deref_mut()
                    .and_then(|f| f.industry.with_machine(pos, |m| m.output.extract(item, n)))
                    .map_or(0, u64::from)
            }
            Medium::Fluid => self
                .factory
                .as_deref_mut()
                .and_then(|f| {
                    f.industry
                        .with_machine(pos, |m| collect_fluid(m, want.key, want.qty))
                })
                .unwrap_or(0),
        }
    }

    fn stalled(&self, machine: MachineId) -> Option<Stall> {
        let pos = self.place(machine)?;
        let factory = &self.factory.as_ref()?.industry.shop.factory;
        let id = factory.machines.machine_at(pos)?;
        match factory.plant.machine(id).status() {
            Status::Paused(Wait::None) | Status::Running => None,
            Status::Paused(_) => Some(Stall::NoPower),
            Status::Idle(Block::OutputFull(_) | Block::FluidFull(_)) => Some(Stall::OutputFull),
            Status::Idle(_) => None,
        }
    }

    fn reclaim(
        &mut self,
        machine: MachineId,
        keep: &BTreeMap<(Medium, u32), u64>,
        vault: &mut dyn Stock,
    ) -> bool {
        let (port_id, _) = split_machine_id(machine);
        if self
            .providers
            .position(port_id)
            .is_some_and(|port| self.world.block(port).is_none())
        {
            return true;
        }
        let Some(pos) = self.place(machine) else {
            return false;
        };
        let Some(factory) = self.factory.as_deref_mut() else {
            return true;
        };
        reclaim_machine(factory, pos, self.items, keep, vault)
    }
}

#[cfg(test)]
mod tests;
