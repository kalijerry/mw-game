//! 从 `grid` 拆出：`set_free_output`、`stored`、`dispatch` 等。

use super::*;

impl Grid {
    /// Current output of a free source such as sun or wind.
    pub fn set_free_output(&mut self, source: usize, power: Power) {
        if self.free[source] != power {
            self.free[source] = power;
            Arc::make_mut(&mut self.supply);
        }
    }

    /// Returns the energy currently held by `store`, in milliunits.
    pub fn stored(&self, store: usize) -> Energy {
        self.stored[store]
    }

    /// Dispatch using the default priority-preserving flow allocator.
    /// Use [`Grid::allocate`] to select another strategy explicitly.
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

    /// Compare the variable inputs of [Grid::allocation_input] in place.
    /// The caller must also compare [Grid::layout_token] and load requests.
    /// With the same layout, stored energy determines the room for charging.
    pub fn matches_supply(&self, sources: &[Power], stored: &[Energy]) -> bool {
        stored == self.stored
            && sources.len() == self.spec.sources.len()
            && sources
                .iter()
                .enumerate()
                .all(|(i, &power)| self.source_available(i) == power)
    }

    /// Allocates `loads` with `allocator`, taking certified mesh or greedy-line fast paths when eligible.
    pub fn allocate(&self, allocator: &dyn Allocator, loads: &[LoadReq]) -> Allocation {
        debug_assert!(self.deferred.is_none(), "topology batch still open");
        let spec = &self.spec;
        if !self.topo.directed
            && spec.links.len() >= spec.nodes.saturating_sub(2)
            && (spec.sources.len() == 1 || allocator.supports_multi_source_windows())
            && allocator.supports_mesh_windows()
            && allocator.supports_flow_windows()
        {
            if let Some(allocation) = self.mesh_dispatch(loads) {
                return allocation;
            }
        }
        if !self.topo.directed
            && allocator.supports_greedy_line()
            && spec.links.len() >= spec.nodes.saturating_sub(2)
            && spec.links.len() <= spec.nodes
        {
            if let Some(allocation) = self.greedy_line(loads) {
                return allocation;
            }
        }
        allocator.allocate(&self.allocation_input(loads))
    }

    /// Capture the exact inputs used by [Grid::allocate], including current
    /// supply limits. Advancing time still requires a fresh [Grid::next_event_ms].
    pub fn allocation_input<'a>(&'a self, loads: &'a [LoadReq]) -> AllocInput<'a> {
        let spec = &self.spec;
        AllocInput {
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
        }
    }
}
