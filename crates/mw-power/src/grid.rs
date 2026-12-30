//! Settlement layer: owns fuel and stored energy and applies an allocation over time.

mod priority;
mod settlement;
mod slot;
use crate::alloc::{AllocInput, Allocation, Allocator};
use crate::mesh::Cycle;
use crate::topology::{build_topology, Topology};
use crate::types::*;
pub use settlement::{FuelWindow, SourceIndex};
use std::sync::Arc;
mod set_free_output;

/// Mutable grid state owning the network spec, topology, fuel, free output, and stored energy.
#[derive(Clone, Debug)]
pub struct Grid {
    pub(crate) spec: GridSpec,
    topo: Topology,
    layout: Arc<()>,
    pub(crate) supply: Arc<()>,
    detached: Option<slot::Detached>,
    /// Between `defer_topology` and `finish_topology`: whether an edit came in.
    deferred: Option<bool>,
    pub(crate) cycle: Option<Cycle>,
    fuel: Vec<Energy>,
    free: Vec<Power>,
    pub(crate) stored: Vec<Energy>,
}

impl Grid {
    /// Builds a grid from `spec` with empty fuel, zero free output, and empty stores.
    pub fn new(spec: GridSpec) -> Self {
        let topo = build_topology(&spec);
        Self {
            fuel: vec![0; spec.sources.len()],
            free: vec![0; spec.sources.len()],
            stored: vec![0; spec.stores.len()],
            spec,
            topo,
            cycle: None,
            layout: Arc::new(()),
            supply: Arc::new(()),
            detached: None,
            deferred: None,
        }
    }

    /// Returns the current [`GridSpec`].
    pub fn spec(&self) -> &GridSpec {
        &self.spec
    }

    /// Returns the current [`Topology`] (stale while a topology batch is open).
    pub fn topology(&self) -> &Topology {
        &self.topo
    }

    /// Replace the node set and links, for example after cables were placed or
    /// broken. Fuel, free output and stored energy stay as they are. Callers move
    /// the terminals that sat on removed nodes with `set_source_node` and
    /// `set_store_node` before the next allocation.
    pub fn set_network(&mut self, nodes: usize, links: Vec<Link>) {
        self.spec.nodes = nodes;
        self.spec.links = links;
        self.rebuild_after_edit();
    }

    /// Remove a cable in link order, shifting later indices down by one.
    /// Keep terminal numbering. A certified loop cut preserves all segments.
    pub fn remove_cable(&mut self, index: usize) -> Result<Link, &'static str> {
        let link = self.spec.links.get(index).ok_or("unknown link")?;
        if !matches!(link.kind, LinkKind::Cable { .. }) {
            return Err("expected a cable");
        }
        let link = self.spec.links.remove(index);
        self.layout = Arc::new(());
        if self.detached.is_some() || !self.cycle.as_mut().is_some_and(|c| c.open(index, link)) {
            self.rebuild_after_edit();
        }
        Ok(link)
    }

    /// Insert a cable before this link index, or append at the current length.
    /// As with [Grid::set_network], the link order breaks shortest-path ties.
    pub fn insert_cable(&mut self, index: usize, link: Link) -> Result<(), &'static str> {
        if index > self.spec.links.len() || link.a >= self.spec.nodes || link.b >= self.spec.nodes {
            return Err("unknown link index or node");
        }
        if !matches!(link.kind, LinkKind::Cable { .. }) {
            return Err("expected a cable");
        }
        self.spec.links.insert(index, link);
        self.layout = Arc::new(());
        if self.detached.is_some() || !self.cycle.as_mut().is_some_and(|c| c.close(index, link)) {
            self.rebuild_after_edit();
        }
        Ok(())
    }

    pub(crate) fn rebuild_after_edit(&mut self) {
        self.cycle = None;
        self.detached = None;
        self.layout = Arc::new(());
        match &mut self.deferred {
            Some(edited) => *edited = true,
            None => self.topo = build_topology(&self.spec),
        }
    }

    /// Hold back the topology rebuild while many terminals or links change, so a
    /// batch costs one rebuild instead of one per edit. Until
    /// [`Grid::finish_topology`], [`Grid::topology`] is stale, the grid must not
    /// be asked for an allocation, and slot edits are refused. Calling it again
    /// before that has no further effect.
    pub fn defer_topology(&mut self) {
        self.deferred.get_or_insert(false);
    }

    /// End a batch. Rebuilds the topology if anything changed since
    /// [`Grid::defer_topology`], otherwise leaves the layout as it was.
    pub fn finish_topology(&mut self) {
        if self.deferred.take() == Some(true) {
            self.rebuild_after_edit();
        }
    }

    /// Move many terminals at once with one topology rebuild. Pairs are
    /// `(index, node)`.
    pub fn set_terminal_nodes(&mut self, sources: &[(usize, usize)], stores: &[(usize, usize)]) {
        for &(i, node) in sources {
            self.spec.sources[i].port.node = node;
        }
        for &(i, node) in stores {
            self.spec.stores[i].port.node = node;
        }
        self.rebuild_after_edit();
    }

    /// Change what a source can push: its port tier and output cap. Does nothing
    /// if both are already so.
    pub fn set_source_rating(&mut self, source: usize, tier: u8, max_output: Power) {
        let s = &mut self.spec.sources[source];
        if (s.port.tier, s.max_output) == (tier, max_output) {
            return;
        }
        (s.port.tier, s.max_output) = (tier, max_output);
        self.rebuild_after_edit();
    }

    /// Moves `source` to `node` and rebuilds topology (or marks a deferred batch dirty).
    pub fn set_source_node(&mut self, source: usize, node: usize) {
        self.spec.sources[source].port.node = node;
        self.rebuild_after_edit();
    }

    /// Moves `store` to `node` and rebuilds topology (or marks a deferred batch dirty).
    pub fn set_store_node(&mut self, store: usize, node: usize) {
        self.spec.stores[store].port.node = node;
        self.rebuild_after_edit();
    }

    /// Add a terminal and return its index, which stays valid for the grid's life.
    pub fn add_source(&mut self, source: Source) -> usize {
        self.spec.sources.push(source);
        self.fuel.push(0);
        self.free.push(0);
        self.rebuild_after_edit();
        self.spec.sources.len() - 1
    }

    /// Appends a store terminal with zero stored energy and returns its permanent index.
    pub fn add_store(&mut self, store: Store) -> usize {
        self.spec.stores.push(store);
        self.stored.push(0);
        self.rebuild_after_edit();
        self.spec.stores.len() - 1
    }

    /// Take a source off the grid. Its index is kept so others stay valid. Returns
    /// the fuel it still held.
    pub fn retire_source(&mut self, source: usize) -> Energy {
        self.spec.sources[source].port.node = usize::MAX;
        self.free[source] = 0;
        self.rebuild_after_edit();
        std::mem::take(&mut self.fuel[source])
    }

    /// Adds `energy` milliunits to `source`'s fuel buffer and bumps the supply token if availability changes.
    pub fn add_fuel(&mut self, source: usize, energy: Energy) {
        let before = self.source_available(source);
        self.fuel[source] += energy;
        if before != self.source_available(source) {
            Arc::make_mut(&mut self.supply);
        }
    }

    /// Returns the remaining fuel energy in `source`, in milliunits.
    pub fn fuel(&self, source: usize) -> Energy {
        self.fuel[source]
    }

    /// Empty a source's fuel buffer and return what it held, for a host that withdraws
    /// its supply (a multiblock that lost its structure) without retiring the terminal.
    pub fn take_fuel(&mut self, source: usize) -> Energy {
        let before = self.source_available(source);
        let held = std::mem::take(&mut self.fuel[source]);
        if before != self.source_available(source) {
            Arc::make_mut(&mut self.supply);
        }
        held
    }

    /// What a free source can deliver now, whether or not anything draws it.
    pub fn free_output(&self, source: usize) -> Power {
        self.free[source]
    }
}
