//! Extra wiring terminals owned by a host module (for example heaters). They
//! join every network build, so the host never has to rewire on its own and
//! discard the layout that makes a local cable edit possible.

use super::drive::Part;
use super::{CableKind, CableMap, TIER_CAPACITY};
use crate::Factory;
use mw_power::Power;
use mw_world::{BlockId, BlockPos};
use std::collections::BTreeSet;

impl CableMap {
    /// Registers `base:cable` (tier 0) and `base:cable_t0` to `base:cable_t7` for
    /// every name the registry knows. Returns how many blocks were registered.
    pub fn register_tiers(&mut self, reg: &dyn mw_world::BlockRegistry) -> usize {
        let mut n = 0;
        let names = std::iter::once(("base:cable".to_string(), 0u8))
            .chain((0..=7u8).map(|t| (format!("base:cable_t{t}"), t)));
        for (name, tier) in names {
            if let Some(id) = reg.lookup(&name) {
                let capacity = TIER_CAPACITY[usize::from(tier)];
                self.register(
                    id,
                    CableKind {
                        rated_tier: tier,
                        capacity,
                    },
                );
                n += 1;
            }
        }
        n
    }
}

impl Factory {
    /// Whether `block` can take part in mechanical drive: a drive part, a machine,
    /// or a store a wheel can charge. A generator only gives power out. Hosts that
    /// draw through terminals of their own add their blocks to this.
    pub fn takes_drive(&self, block: BlockId) -> bool {
        let base = self.machines.base(self.base_block(block));
        self.cables.drives.part(block).is_some()
            || self.machines.is_machine(base)
            || self.power.is_storage(base)
    }

    /// Whether `block` is a gearbox, which only passes rotation on.
    pub fn is_gearbox(&self, block: BlockId) -> bool {
        self.cables.drives.part(self.base_block(block)) == Some(Part::Gearbox)
    }

    /// Whether `block` is a water wheel or wind hub, which takes no items or fluids.
    pub fn is_wheel(&self, block: BlockId) -> bool {
        self.cables.drives.part(self.base_block(block)) == Some(Part::Source)
    }

    /// Whether `block` is a shaft engine, which cables pass by.
    pub fn is_shaft_engine(&self, block: BlockId) -> bool {
        self.cables.drives.part(self.base_block(block)) == Some(Part::Engine)
    }

    /// Whether `block` links directly to cables (cable switches/meters, transformers,
    /// diodes, bus grid-side blocks, converter cabinets and central inverters).
    pub fn is_cable_link_block(&self, block: BlockId) -> bool {
        let base = self.base_block(block);
        self.cables.is_cable(base)
            || self.cables.is_transformer(base)
            || self.cables.is_diode(base)
            || self.cables.bus.is_grid_side(base)
            || self.cables.is_converter_grid_side(base)
    }

    /// Replace the set of extra terminals. The network is rebuilt only when the
    /// set changes; an equal set leaves wiring and the local-edit layout alone.
    pub fn set_extra_terminals(&mut self, terminals: &[BlockPos]) {
        self.cables.extra_base = terminals.iter().copied().collect();
        self.sync_extra_terminals();
    }

    /// Replace one named group of extra terminals without disturbing other groups
    /// (such as kilns/smelters). Rebuilds the network only when the merged set changes.
    pub fn set_extra_terminals_group(&mut self, group: &'static str, terminals: &[BlockPos]) {
        if terminals.is_empty() {
            self.cables.extra_groups.remove(group);
        } else {
            self.cables
                .extra_groups
                .insert(group, terminals.iter().copied().collect());
        }
        self.sync_extra_terminals();
    }

    fn sync_extra_terminals(&mut self) {
        let mut want = self.cables.extra_base.clone();
        for set in self.cables.extra_groups.values() {
            want.extend(set.iter().copied());
        }
        if self.cables.extra.keys().copied().collect::<BTreeSet<_>>() == want {
            return;
        }
        self.cables.extra = want.into_iter().map(|p| (p, 0)).collect();
        let mut base = self.machines.positions();
        base.extend(self.power.positions());
        self.connect_cables(&base);
    }

    /// Set how much single cables carry right now (a superconducting run that is
    /// or is not cold). Positions without a cable are ignored. The network is
    /// rebuilt only when some value differs.
    pub fn set_cable_capacity(&mut self, cables: impl IntoIterator<Item = (BlockPos, Power)>) {
        let mut changed = false;
        for (pos, capacity) in cables {
            let Some(&kind) = self.cables.wires.at.get(&pos) else {
                continue;
            };
            let kind = crate::CableKind { capacity, ..kind };
            changed |= self.cables.wires.set(pos, Some(kind));
        }
        if changed {
            self.cables.layout = None;
            let mut base = self.machines.positions();
            base.extend(self.power.positions());
            self.connect_cables(&base);
        }
    }

    /// How much the single cable at `pos` carries right now.
    pub fn cable_capacity(&self, pos: BlockPos) -> Option<Power> {
        self.cables.wires.at.get(&pos).map(|k| k.capacity)
    }

    /// Grid node an extra terminal is attached to in the current network.
    pub fn extra_terminal_node(&self, pos: BlockPos) -> Option<usize> {
        self.cables.extra.get(&pos).copied()
    }
}
