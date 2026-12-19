//! Settlement layer: owns fuel and stored energy and applies an allocation over time.

use crate::alloc::{AllocInput, Allocation, Allocator};
use crate::topology::{build_topology, Topology};
use crate::types::*;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_GRID_ID: AtomicU64 = AtomicU64::new(1);

fn next_grid_id() -> u64 {
    NEXT_GRID_ID.fetch_add(1, Ordering::Relaxed)
}

#[derive(Debug)]
pub struct Grid {
    id: u64,
    topo_epoch: u64,
    comp_epoch: Vec<u64>,
    spec: GridSpec,
    topo: Topology,
    fuel: Vec<Energy>,
    free: Vec<Power>,
    stored: Vec<Energy>,
}

impl Clone for Grid {
    fn clone(&self) -> Self {
        Self {
            id: next_grid_id(),
            topo_epoch: self.topo_epoch,
            comp_epoch: self.comp_epoch.clone(),
            spec: self.spec.clone(),
            topo: self.topo.clone(),
            fuel: self.fuel.clone(),
            free: self.free.clone(),
            stored: self.stored.clone(),
        }
    }
}

impl Grid {
    pub fn new(spec: GridSpec) -> Self {
        let topo = build_topology(&spec);
        let comp_epoch = vec![0; topo.comp.comp_count];
        Self {
            id: next_grid_id(),
            topo_epoch: 0,
            comp_epoch,
            fuel: vec![0; spec.sources.len()],
            free: vec![0; spec.sources.len()],
            stored: vec![0; spec.stores.len()],
            spec,
            topo,
        }
    }

    pub(crate) fn id(&self) -> u64 {
        self.id
    }

    pub(crate) fn topo_epoch(&self) -> u64 {
        self.topo_epoch
    }

    pub(crate) fn comp_epochs(&self) -> &[u64] {
        &self.comp_epoch
    }

    /// Number of connected components over usable links.
    pub fn component_count(&self) -> usize {
        self.topo.comp.comp_count
    }

    pub fn spec(&self) -> &GridSpec {
        &self.spec
    }

    pub fn topology(&self) -> &Topology {
        &self.topo
    }

    fn rebuild_topology(&mut self) {
        self.topo = build_topology(&self.spec);
        self.topo_epoch = self.topo_epoch.wrapping_add(1);
        self.comp_epoch.clear();
        self.comp_epoch.resize(self.topo.comp.comp_count, 0);
    }

    fn bump_node_comp(&mut self, node: usize) {
        if let Some(&c) = self.topo.comp.comp_of.get(node) {
            self.comp_epoch[c] = self.comp_epoch[c].wrapping_add(1);
        }
    }

    fn source_effective(&self, i: usize) -> Power {
        if self.topo.source_status[i] != TermStatus::Ok {
            return 0;
        }
        let s = &self.spec.sources[i];
        self.source_available(i)
            .min(s.max_output)
            .min(s.port.capacity())
    }

    fn store_effective(&self, i: usize) -> (Power, Power) {
        if self.topo.store_status[i] != TermStatus::Ok {
            return (0, 0);
        }
        let s = &self.spec.stores[i];
        let cap = s.port.capacity();
        let e = self.stored[i];
        (e.min(cap), (s.capacity - e).min(cap))
    }

    /// Replace the node set and links, keeping terminal energy states.
    pub fn set_network(&mut self, nodes: usize, links: Vec<Link>) {
        self.spec.nodes = nodes;
        self.spec.links = links;
        self.rebuild_topology();
    }

    /// Move many terminals at once with one topology rebuild. Pairs are `(index, node)`.
    pub fn set_terminal_nodes(&mut self, sources: &[(usize, usize)], stores: &[(usize, usize)]) {
        for &(i, node) in sources {
            self.spec.sources[i].port.node = node;
        }
        for &(i, node) in stores {
            self.spec.stores[i].port.node = node;
        }
        self.rebuild_topology();
    }

    pub fn set_source_node(&mut self, source: usize, node: usize) {
        self.spec.sources[source].port.node = node;
        self.rebuild_topology();
    }

    pub fn set_store_node(&mut self, store: usize, node: usize) {
        self.spec.stores[store].port.node = node;
        self.rebuild_topology();
    }

    /// Add a terminal and return its index, which stays valid for the grid's life.
    pub fn add_source(&mut self, source: Source) -> usize {
        self.spec.sources.push(source);
        self.fuel.push(0);
        self.free.push(0);
        self.rebuild_topology();
        self.spec.sources.len() - 1
    }

    pub fn add_store(&mut self, store: Store) -> usize {
        self.spec.stores.push(store);
        self.stored.push(0);
        self.rebuild_topology();
        self.spec.stores.len() - 1
    }

    /// Take a source off the grid. Its index is kept so others stay valid.
    pub fn retire_source(&mut self, source: usize) -> Energy {
        self.spec.sources[source].port.node = usize::MAX;
        self.free[source] = 0;
        self.rebuild_topology();
        std::mem::take(&mut self.fuel[source])
    }

    /// Take a store off the grid and return the energy it held.
    pub fn retire_store(&mut self, store: usize) -> Energy {
        self.spec.stores[store].port.node = usize::MAX;
        self.rebuild_topology();
        std::mem::take(&mut self.stored[store])
    }

    pub fn add_fuel(&mut self, source: usize, energy: Energy) {
        let old = self.source_effective(source);
        self.fuel[source] += energy;
        if self.source_effective(source) != old {
            self.bump_node_comp(self.spec.sources[source].port.node);
        }
    }

    pub fn fuel(&self, source: usize) -> Energy {
        self.fuel[source]
    }

    /// Current output of a free source such as sun or wind.
    pub fn set_free_output(&mut self, source: usize, power: Power) {
        let old = self.source_effective(source);
        self.free[source] = power;
        if self.source_effective(source) != old {
            self.bump_node_comp(self.spec.sources[source].port.node);
        }
    }

    pub fn stored(&self, store: usize) -> Energy {
        self.stored[store]
    }

    pub fn set_stored(&mut self, store: usize, energy: Energy) {
        let old = self.store_effective(store);
        self.stored[store] = energy.min(self.spec.stores[store].capacity);
        if self.store_effective(store) != old {
            self.bump_node_comp(self.spec.stores[store].port.node);
        }
    }

    /// Dispatch using the default priority-preserving flow allocator.
    pub fn dispatch(&self, loads: &[LoadReq]) -> Allocation {
        self.allocate(&crate::FlowAllocator, loads)
    }

    pub(crate) fn source_available(&self, i: usize) -> Power {
        let s = &self.spec.sources[i];
        match s.kind {
            SourceKind::Fuel => s.max_output.min(self.fuel[i]),
            SourceKind::Free => self.free[i],
        }
    }

    pub fn allocate(&self, allocator: &dyn Allocator, loads: &[LoadReq]) -> Allocation {
        let spec = &self.spec;
        allocator.allocate(&AllocInput {
            spec,
            topo: &self.topo,
            source_avail: (0..spec.sources.len())
                .map(|i| self.source_available(i))
                .collect(),
            store_avail: self.stored.to_vec(),
            store_room: spec
                .stores
                .iter()
                .zip(&self.stored)
                .map(|(s, e)| s.capacity - e)
                .collect(),
            loads,
        })
    }

    /// Milliseconds until a fuel tank or store changes regime under this allocation.
    pub fn next_event_ms(&self, alloc: &Allocation) -> Option<u64> {
        let mut best: Option<u64> = None;
        let mut note = |dt: u64| best = Some(best.map_or(dt, |b| b.min(dt)).max(1));
        for (i, &out) in alloc.source_out.iter().enumerate() {
            if out > 0 && self.spec.sources[i].kind == SourceKind::Fuel {
                note(self.fuel[i] / out);
            }
        }
        for (i, store) in self.spec.stores.iter().enumerate() {
            let held = self.stored[i];
            let drain = alloc.store_out[i] + if held > 0 { store.leak } else { 0 };
            let fill = alloc.store_in[i];
            if drain > fill && held > 0 {
                note(held / (drain - fill));
            } else if fill > drain {
                note((store.capacity - held) / (fill - drain));
            }
        }
        best
    }

    /// Apply the allocation for `dt_ms`. Callers cap `dt_ms` by [`Grid::next_event_ms`].
    pub fn advance(&mut self, alloc: &Allocation, dt_ms: u64) {
        for (i, &out) in alloc.source_out.iter().enumerate() {
            if out > 0 && self.spec.sources[i].kind == SourceKind::Fuel {
                let old = self.source_effective(i);
                self.fuel[i] = self.fuel[i].saturating_sub(out * dt_ms);
                if self.source_effective(i) != old {
                    self.bump_node_comp(self.spec.sources[i].port.node);
                }
            }
        }
        for i in 0..self.spec.stores.len() {
            let (leak, cap, node) = {
                let s = &self.spec.stores[i];
                (s.leak, s.capacity, s.port.node)
            };
            let gain = alloc.store_in[i] * dt_ms;
            let loss = (alloc.store_out[i] + leak) * dt_ms;
            let next = (self.stored[i] + gain).saturating_sub(loss).min(cap);
            if next != self.stored[i] {
                let old = self.store_effective(i);
                self.stored[i] = next;
                if self.store_effective(i) != old {
                    self.bump_node_comp(node);
                }
            }
        }
    }
}
