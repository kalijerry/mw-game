//! Per-component dirty cache for lock-free incremental grid dispatch.

use crate::alloc::{partition_loads, scatter_component, LoadResult};
use crate::dispatch::{allocate_component, CompAllocation};
use crate::grid::Grid;
use crate::route::Method;
use crate::types::LoadReq;
use crate::{Allocation, Allocator};

#[derive(Clone, Debug)]
struct CompEntry {
    epoch: u64,
    loads: Vec<LoadReq>,
    alloc: CompAllocation,
}

/// Lock-free (`Send + Sync`) per-component dispatch cache owned by a caller such as `Plant`.
///
/// Keyed by `(grid_id, topo_epoch, method)` plus per-component `(comp_epoch, comp_loads)`.
#[derive(Clone, Debug, Default)]
pub struct DispatchCache {
    grid_id: u64,
    topo_epoch: u64,
    method: Option<u8>,
    entries: Vec<Option<CompEntry>>,
    counts: Vec<usize>,
    offsets: Vec<usize>,
    cursors: Vec<usize>,
    scratch_loads: Vec<LoadReq>,
    scratch_pos: Vec<usize>,
}

impl DispatchCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear(&mut self) {
        self.grid_id = 0;
        self.topo_epoch = 0;
        self.method = None;
        self.entries.clear();
    }

    fn sync_header(&mut self, grid_id: u64, topo_epoch: u64, method: u8, comp_count: usize) {
        if self.grid_id != grid_id
            || self.topo_epoch != topo_epoch
            || self.method != Some(method)
            || self.entries.len() != comp_count
        {
            self.grid_id = grid_id;
            self.topo_epoch = topo_epoch;
            self.method = Some(method);
            self.entries.clear();
            self.entries.resize_with(comp_count, || None);
        }
    }

    pub(crate) fn allocate(&mut self, grid: &Grid, method_id: u8, loads: &[LoadReq]) -> Allocation {
        let spec = grid.spec();
        let topo = grid.topology();
        let comp = &topo.comp;
        let method = if method_id == 0 {
            Method::Greedy
        } else {
            Method::Flow
        };
        self.sync_header(grid.id(), grid.topo_epoch(), method_id, comp.comp_count);

        let mut out = Allocation {
            loads: vec![
                LoadResult {
                    id: 0,
                    granted: 0,
                    wait: crate::Wait::None,
                };
                loads.len()
            ],
            source_out: vec![0; spec.sources.len()],
            store_out: vec![0; spec.stores.len()],
            store_in: vec![0; spec.stores.len()],
            link_used: vec![0; spec.links.len()],
        };

        partition_loads(
            topo,
            loads,
            &mut self.counts,
            &mut self.offsets,
            &mut self.cursors,
            &mut self.scratch_loads,
            &mut self.scratch_pos,
            &mut out.loads,
        );

        let comp_epochs = grid.comp_epochs();
        for (c, &epoch) in comp_epochs.iter().enumerate().take(comp.comp_count) {
            let start = self.offsets[c];
            let end = self.offsets[c + 1];
            let comp_loads = &self.scratch_loads[start..end];
            let comp_pos = &self.scratch_pos[start..end];
            let hit = self.entries[c]
                .as_ref()
                .is_some_and(|e| e.epoch == epoch && e.loads.as_slice() == comp_loads);
            let alloc = if hit {
                &self.entries[c].as_ref().expect("hit checked").alloc
            } else {
                let fresh = allocate_component(
                    spec,
                    comp,
                    c,
                    method,
                    comp_loads,
                    |i| grid.source_available(i),
                    |i| grid.stored(i),
                    |i| spec.stores[i].capacity - grid.stored(i),
                );
                match &mut self.entries[c] {
                    Some(entry) => {
                        entry.epoch = epoch;
                        entry.loads.clear();
                        entry.loads.extend_from_slice(comp_loads);
                        entry.alloc = fresh;
                    }
                    slot @ None => {
                        *slot = Some(CompEntry {
                            epoch,
                            loads: comp_loads.to_vec(),
                            alloc: fresh,
                        });
                    }
                }
                &self.entries[c].as_ref().expect("inserted").alloc
            };
            scatter_component(comp, c, alloc, comp_pos, &mut out);
        }
        out
    }
}

impl Grid {
    /// Dispatch using `cache` to skip unchanged components. Falls back to
    /// [`Grid::allocate`] for custom allocators outside the built-in routers.
    pub fn allocate_cached(
        &self,
        allocator: &dyn Allocator,
        loads: &[LoadReq],
        cache: &mut DispatchCache,
    ) -> Allocation {
        match allocator.alloc_method() {
            Some(method_id) => cache.allocate(self, method_id, loads),
            None => self.allocate(allocator, loads),
        }
    }

    /// Dispatch independent connected components concurrently via `pool`.
    pub fn allocate_parallel<P: crate::PageExecutor>(
        &self,
        allocator: &dyn Allocator,
        loads: &[LoadReq],
        pool: &P,
    ) -> Allocation {
        let Some(method_id) = allocator.alloc_method() else {
            return self.allocate(allocator, loads);
        };
        if !allocator.supports_independent_networks() || self.component_count() <= 1 {
            return self.allocate(allocator, loads);
        }
        let method = if method_id == 0 {
            Method::Greedy
        } else {
            Method::Flow
        };
        let (spec, topo) = (self.spec(), self.topology());
        let comp = &topo.comp;
        let mut out = Allocation {
            loads: vec![
                LoadResult {
                    id: 0,
                    granted: 0,
                    wait: crate::Wait::None,
                };
                loads.len()
            ],
            source_out: vec![0; spec.sources.len()],
            store_out: vec![0; spec.stores.len()],
            store_in: vec![0; spec.stores.len()],
            link_used: vec![0; spec.links.len()],
        };
        let (mut counts, mut offsets, mut cursors) = (Vec::new(), Vec::new(), Vec::new());
        let (mut scratch_loads, mut scratch_pos) = (Vec::new(), Vec::new());
        partition_loads(
            topo,
            loads,
            &mut counts,
            &mut offsets,
            &mut cursors,
            &mut scratch_loads,
            &mut scratch_pos,
            &mut out.loads,
        );
        let mut tasks: Vec<(usize, CompAllocation)> = (0..comp.comp_count)
            .filter(|&c| offsets[c] != offsets[c + 1] || comp.comp_stores[c].1 > 0)
            .map(|c| (c, CompAllocation::default()))
            .collect();
        tasks.sort_by_key(|&(c, _)| {
            std::cmp::Reverse(comp.comp_links[c].1 + (offsets[c + 1] - offsets[c]))
        });
        pool.for_each(&mut tasks, 1, |_, page| {
            let (c, slot) = &mut page[0];
            let (s, e) = (offsets[*c], offsets[*c + 1]);
            *slot = allocate_component(
                spec,
                comp,
                *c,
                method,
                &scratch_loads[s..e],
                |i| self.source_available(i),
                |i| self.stored(i),
                |i| spec.stores[i].capacity - self.stored(i),
            );
        });
        tasks.sort_by_key(|&(c, _)| c);
        for (c, ca) in &tasks {
            let (s, e) = (offsets[*c], offsets[*c + 1]);
            scatter_component(comp, *c, ca, &scratch_pos[s..e], &mut out);
        }
        out
    }
}
