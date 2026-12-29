//! Machines as block entities: world block changes create and remove machines.

use crate::gate::Gate;
use crate::inventory::Inventory;
use crate::machine::Machine;
use crate::plant::Plant;
use crate::recipe::{FluidId, ItemId};
use crate::state::MachineState;
use mw_power::Port;
use mw_world::{BlockId, BlockPos, WorldEvent};
use std::collections::BTreeMap;
use std::sync::{Arc, Weak};

/// What a machine block becomes when placed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MachineKind {
    pub tier: u8,
    pub slots: usize,
    pub width: u8,
    pub input_cap: u32,
    pub output_cap: u32,
    /// Fluid tank capacities in millilitres, by recipe position.
    pub tanks_in: Vec<u32>,
    pub tanks_out: Vec<u32>,
}

/// Items returned to the player when a machine block is broken or replaced.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dropped {
    pub pos: BlockPos,
    pub items: Vec<(ItemId, u32)>,
    /// Fluid left in tanks and running batches, in millilitres. Spilled, not stored.
    pub fluids: Vec<(FluidId, u32)>,
}

/// Maps block positions to machine ids in a [`Plant`]. Ids stay valid until the
/// block goes away, so the GUI and logistics can hold them.
#[derive(Default)]
pub struct BlockEntities {
    layout: Arc<()>,
    kinds: BTreeMap<BlockId, MachineKind>,
    /// Look variants of a machine block (see `mw_world::glow`) to the block they look like.
    bases: BTreeMap<BlockId, BlockId>,
    pub(crate) at: BTreeMap<BlockPos, usize>,
    pub(crate) observed: crate::factory::Terminals,
    next_port_seq: u32,
    /// Saved state waiting for the machine block at that position to appear.
    parked: BTreeMap<BlockPos, MachineState>,
    /// 马上要原地换档的位置：换方块时库存和设置跟过去，不退给玩家。
    swapping: std::collections::BTreeSet<BlockPos>,
    gate: Option<Gate>,
    pub(crate) source_gate: Option<Gate>,
    pub(crate) gates: BTreeMap<BlockPos, Gate>,
    /// 机器方块冷启动的升温毫秒数；没登记的机器没有升温。
    warmups: BTreeMap<BlockId, u64>,
    /// 机器方块的换产清洗表；没登记的机器换配方不用洗。
    flushes: BTreeMap<BlockId, std::sync::Arc<BTreeMap<u32, u64>>>,
    /// 机器方块里要拉开距离的配方。
    standoffs: BTreeMap<BlockId, std::sync::Arc<crate::Standoff>>,
    heat_links: BTreeMap<BlockId, std::sync::Arc<std::collections::BTreeSet<u32>>>,
    pub(crate) recipe_inputs: BTreeMap<BlockId, Arc<crate::recipe_filter::RecipeInputs>>,
    pub(crate) bodies: crate::bodies::Bodies,
    /// 机器方块一批并几份配方；没登记的是一份。
    bulks: BTreeMap<BlockId, u32>,
    /// 机器方块需要的世界条件（水面/白天）。
    pub(crate) world_inputs: BTreeMap<BlockId, crate::WorldInput>,
    /// 需要手动/信号控制的阀门方块。
    pub(crate) controlled: std::collections::BTreeSet<BlockId>,
    /// 排水口方块和已放下的排水口位置。
    pub(crate) outfalls: crate::sea_intake::Outfalls,
    /// 已放置且依赖水面的机器位置。
    pub(crate) water_machines: std::collections::BTreeSet<BlockPos>,
    /// 已放置且依赖白天的机器位置。
    pub(crate) daylight_machines: std::collections::BTreeSet<BlockPos>,
    /// 新放置或重建、尚未核对世界条件的机器位置。
    pub(crate) pending_world: std::collections::BTreeSet<BlockPos>,
}

impl BlockEntities {
    pub(crate) fn layout_token(&self) -> Weak<()> {
        Arc::downgrade(&self.layout)
    }

    pub(crate) fn has_parked(&self, pos: BlockPos) -> bool {
        self.parked.contains_key(&pos)
    }

    pub fn register(&mut self, block: BlockId, kind: MachineKind) {
        self.layout = Arc::default();
        self.kinds.insert(block, kind);
    }

    /// 给机器方块设冷启动升温时间（毫秒），新放下的机器按它升温。
    pub fn set_warmup(&mut self, block: BlockId, ms: u64) {
        self.warmups.insert(block, ms);
    }

    /// 给机器方块设换产清洗表（配方号到清洗毫秒数）。
    pub fn set_flush(&mut self, block: BlockId, flush: BTreeMap<u32, u64>) {
        self.flushes.insert(block, std::sync::Arc::new(flush));
    }

    /// 给机器方块设挑环境的配方。
    pub fn set_standoff(&mut self, block: BlockId, recipes: crate::Standoff) {
        self.standoffs.insert(block, std::sync::Arc::new(recipes));
    }

    /// 给机器方块设能借邻炉热量的配方。
    pub fn set_heat_links(&mut self, block: BlockId, recipes: std::collections::BTreeSet<u32>) {
        self.heat_links.insert(block, std::sync::Arc::new(recipes));
    }

    /// 给机器方块设一批并几份配方，新放下和读回的机器都按它开工。
    pub fn set_bulk(&mut self, block: BlockId, runs: u32) {
        self.bulks.insert(block, runs);
    }

    /// Let `variant` (a different look of `base`) be the same kind of machine. A machine at a variant
    /// block recipes as `base`, so swapping the look in place leaves the machine alone.
    pub fn alias(&mut self, base: BlockId, variant: BlockId) {
        if let Some(kind) = self.kinds.get(&base).cloned() {
            self.layout = Arc::default();
            self.kinds.insert(variant, kind);
            self.bases.insert(variant, base);
        }
    }

    /// Connect every machine, now and later, to the world's source gate.
    pub fn set_gate(&mut self, plant: &mut Plant, gate: Gate) {
        for (&pos, &id) in &self.at {
            plant.machine_mut(id).set_gate(gate.clone(), pos);
        }
        self.gate = Some(gate);
    }

    /// 朝向和外观变体归到它们的本名方块，配方按本名登记。
    pub fn base(&self, block: BlockId) -> BlockId {
        self.bases.get(&block).copied().unwrap_or(block)
    }

    pub fn is_machine(&self, block: BlockId) -> bool {
        self.kinds.contains_key(&block)
    }

    /// 方块对应的机器规格；不是机器时为 `None`。
    pub fn kind(&self, block: BlockId) -> Option<&MachineKind> {
        self.kinds.get(&block)
    }

    /// 占好几格的机器从任意一格都查得到。
    pub fn machine_at(&self, pos: BlockPos) -> Option<usize> {
        let at = |p: BlockPos| self.at.get(&p).copied();
        at(pos).or_else(|| at(self.bodies.home(pos)?))
    }

    /// 恰好以 `pos` 为主格的机器。
    pub(crate) fn at(&self, pos: BlockPos) -> Option<usize> {
        self.at.get(&pos).copied()
    }

    /// Saved state for positions whose machine does not exist yet.
    pub fn parked(&self) -> impl Iterator<Item = (&BlockPos, &MachineState)> {
        self.parked.iter()
    }

    /// Keep saved state for the machine that will be created at `pos`.
    pub fn park(&mut self, pos: BlockPos, state: MachineState) {
        self.parked.insert(pos, state);
    }

    /// 取回停放在 `pos`、还没被认领的内容。
    pub(crate) fn unpark(&mut self, pos: BlockPos) -> Option<MachineState> {
        self.parked.remove(&pos)
    }

    /// 下一次 `pos` 处换成另一种机器方块时，把库存、在做的批次和设置带过去。
    pub fn keep_on_swap(&mut self, pos: BlockPos) {
        self.swapping.insert(pos);
    }

    // Plant ids increase on attachment and are never recycled. Avoid taking
    // a machine lock or reading its inventory to reconstruct that order.
    pub(crate) fn attachments(&self) -> impl Iterator<Item = (usize, BlockPos)> + '_ {
        self.at.iter().map(|(&pos, &id)| (id, pos))
    }

    /// Positions of all machine blocks, ascending. Pass them to
    /// [`crate::CableMap::network`] as terminals.
    pub fn positions(&self) -> Vec<BlockPos> {
        self.at.keys().copied().collect()
    }

    /// Move every machine to its node in a rebuilt network, then install the
    /// network. Batches, stock and fuel are untouched.
    pub fn rewire(&self, plant: &mut Plant, net: &crate::Network) {
        self.bind(plant, &net.attach);
        plant.grid_mut().set_network(net.nodes, net.links.clone());
    }

    /// Move every machine to its node without touching the grid. The caller
    /// installs the matching network before the next settlement.
    pub(crate) fn bind(&self, plant: &mut Plant, attach: &BTreeMap<BlockPos, usize>) {
        for (pos, &id) in &self.at {
            if let Some(&node) = attach.get(pos) {
                plant.set_machine_node(id, node);
            }
        }
    }

    /// Apply world events in order. `node_of` says which grid node a block position
    /// connects to, which the cable adapter provides.
    pub fn sync(
        &mut self,
        plant: &mut Plant,
        node_of: impl Fn(BlockPos) -> usize,
        events: &[WorldEvent],
    ) -> Vec<Dropped> {
        self.layout = Arc::default();
        let mut dropped = Vec::new();
        for event in events {
            let WorldEvent::BlockChanged { pos, old, new } = *event else {
                continue;
            };
            let mut saved = self.parked.remove(&pos);
            // 同一台机器转了向，里面的东西留着。
            let turned = old != new && self.base(old) == self.base(new);
            let keep = (self.swapping.remove(&pos) || turned) && self.kinds.contains_key(&new);
            self.bodies.set(pos, new);
            if self.kinds.contains_key(&old) {
                if let Some(machine) = self.at.remove(&pos).and_then(|id| plant.remove_machine(id))
                {
                    self.observed.remove(pos);
                    self.untrack_world_machine(pos);
                    if keep {
                        saved = Some(machine.capture());
                    } else {
                        dropped.push(Dropped {
                            pos,
                            fluids: machine.fluids(),
                            items: machine.dismantle(),
                        });
                    }
                }
            }
            if let Some(kind) = self.kinds.get(&new) {
                // 同批区块扫描和放置事件都可能报告该位置，勿留下仍会自动开工的孤立机器。
                if self.at.contains_key(&pos) {
                    continue;
                }
                let port = Port {
                    node: node_of(pos),
                    tier: kind.tier,
                    width: kind.width,
                    seq: self.next_port_seq,
                };
                self.next_port_seq += 1;
                let base = self.base(new);
                let world_input = self.world_inputs.get(&base).copied();
                let controlled = self.controlled.contains(&base);
                let mut machine = Machine::new(
                    kind.tier,
                    kind.slots,
                    port,
                    Inventory::new(kind.input_cap),
                    Inventory::new(kind.output_cap),
                )
                .with_tanks(&kind.tanks_in, &kind.tanks_out)
                .with_warmup(self.warmups.get(&base).copied().unwrap_or(0))
                .with_flush(self.flushes.get(&base).cloned().unwrap_or_default())
                .with_standoff(self.standoffs.get(&base).cloned().unwrap_or_default())
                .with_heat_links(self.heat_links.get(&base).cloned().unwrap_or_default())
                .with_recipe_inputs(self.recipe_inputs.get(&base).cloned().unwrap_or_default())
                .with_world_input(world_input)
                .with_controlled(controlled);
                machine.world_blocked = world_input.is_some();
                machine.recipe_block = Some(base);
                machine.set_bulk(self.bulks.get(&base).copied().unwrap_or(1));
                if let Some(g) = self.gates.get(&pos) {
                    machine.set_gate(g.clone(), pos);
                } else if let Some(g) = &self.gate {
                    machine.set_gate(g.clone(), pos);
                } else if let Some(g) = &self.source_gate {
                    if !kind.tanks_out.is_empty() {
                        machine.set_gate(g.clone(), pos);
                    }
                }
                let id = plant.add_machine(machine);
                if let Some(state) = saved {
                    plant.machine_mut(id).restore(state);
                }
                self.track_world_machine(pos, world_input);
                self.track_outfall(pos, base);
                self.at.insert(pos, id);
                self.observed.insert(pos, new);
            }
        }
        dropped
    }
}
