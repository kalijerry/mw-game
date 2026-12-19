//! Allocation layer: pure data in, pure data out. Swap [`Allocator`] to change the
//! algorithm; settlement and callers do not care how the answer was found.

use crate::component::ComponentGraph;
use crate::dispatch::{allocate_component, CompAllocation};
use crate::route::Method;
use crate::topology::Topology;
use crate::types::*;

/// Why a load received nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wait {
    None,
    Status(TermStatus),
    /// The load's own port is smaller than its demand.
    PortLimit,
    /// Sources cannot deliver a whole batch.
    SourceShort,
    /// This link (cable or transformer, by index) is the saturated bottleneck.
    Link(usize),
    NoPath,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LoadResult {
    pub id: usize,
    pub granted: Power,
    pub wait: Wait,
}

pub struct AllocInput<'a> {
    pub spec: &'a GridSpec,
    pub topo: &'a Topology,
    /// Output each source could give now, before its own caps.
    pub source_avail: Vec<Power>,
    /// Discharge each store could give now.
    pub store_avail: Vec<Power>,
    /// Energy room, expressed as the power that fills it in one millisecond.
    pub store_room: Vec<Power>,
    /// In priority order: earlier loads are served first.
    pub loads: &'a [LoadReq],
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Allocation {
    pub loads: Vec<LoadResult>,
    pub source_out: Vec<Power>,
    pub store_out: Vec<Power>,
    pub store_in: Vec<Power>,
    pub link_used: Vec<Power>,
}

pub trait Allocator: Send + Sync {
    fn allocate(&self, input: &AllocInput) -> Allocation;

    /// Opt in only if all decisions are local to the supplied network and
    /// concurrent calls on independent networks cannot affect each other.
    fn supports_independent_networks(&self) -> bool {
        false
    }

    /// Allow priority-preserving star and radial allocations and reuse across
    /// unchanged intervals. Only opt in if both are equivalent to this strategy
    /// and calls to `allocate` have no side effects.
    fn supports_flow_windows(&self) -> bool {
        false
    }

    #[doc(hidden)]
    fn alloc_method(&self) -> Option<u8> {
        None
    }
}

/// Loads in order, each by shortest path, whole batch or nothing.
pub struct GreedyAllocator;

/// Maximize grants in load priority order, taking whole batches only.
pub struct FlowAllocator;

impl Allocator for GreedyAllocator {
    fn supports_independent_networks(&self) -> bool {
        true
    }

    fn allocate(&self, input: &AllocInput) -> Allocation {
        allocate(input, Method::Greedy)
    }

    fn alloc_method(&self) -> Option<u8> {
        Some(0)
    }
}

impl Allocator for FlowAllocator {
    fn supports_independent_networks(&self) -> bool {
        true
    }

    fn allocate(&self, input: &AllocInput) -> Allocation {
        allocate(input, Method::Flow)
    }

    fn supports_flow_windows(&self) -> bool {
        true
    }

    fn alloc_method(&self) -> Option<u8> {
        Some(1)
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn partition_loads(
    topo: &Topology,
    loads: &[LoadReq],
    counts: &mut Vec<usize>,
    offsets: &mut Vec<usize>,
    cursors: &mut Vec<usize>,
    scratch_loads: &mut Vec<LoadReq>,
    scratch_pos: &mut Vec<usize>,
    out_loads: &mut [LoadResult],
) {
    let comp_count = topo.comp.comp_count;
    counts.clear();
    counts.resize(comp_count, 0);
    let mut ok = 0usize;
    for (i, load) in loads.iter().enumerate() {
        let st = topo.load_status(load);
        if st == TermStatus::Ok {
            counts[topo.comp.comp_of[load.port.node]] += 1;
            ok += 1;
        } else {
            out_loads[i] = LoadResult {
                id: load.id,
                granted: 0,
                wait: Wait::Status(st),
            };
        }
    }
    offsets.clear();
    offsets.reserve(comp_count + 1);
    offsets.push(0);
    let mut acc = 0;
    for &cnt in counts.iter() {
        acc += cnt;
        offsets.push(acc);
    }
    cursors.clear();
    cursors.extend_from_slice(&offsets[..comp_count]);
    let blank = LoadReq {
        id: 0,
        port: Port {
            node: 0,
            tier: 0,
            width: 0,
            seq: 0,
        },
        min_tier: 0,
        demand: 0,
    };
    scratch_loads.resize(ok, blank);
    scratch_pos.resize(ok, 0);
    for (i, load) in loads.iter().enumerate() {
        if topo.load_status(load) == TermStatus::Ok {
            let c = topo.comp.comp_of[load.port.node];
            let dst = cursors[c];
            cursors[c] = dst + 1;
            scratch_loads[dst] = *load;
            scratch_pos[dst] = i;
        }
    }
}

pub(crate) fn scatter_component(
    comp: &ComponentGraph,
    c: usize,
    ca: &CompAllocation,
    comp_pos: &[usize],
    out: &mut Allocation,
) {
    for (&pos, &res) in comp_pos.iter().zip(&ca.loads) {
        out.loads[pos] = res;
    }
    let (sb, sl) = comp.comp_sources[c];
    for (i, &src) in comp.sources_flat[sb..sb + sl].iter().enumerate() {
        out.source_out[src] = ca.source_out[i];
    }
    let (tb, tl) = comp.comp_stores[c];
    for (i, &st) in comp.stores_flat[tb..tb + tl].iter().enumerate() {
        out.store_out[st] = ca.store_out[i];
        out.store_in[st] = ca.store_in[i];
    }
    let (lb, ll) = comp.comp_links[c];
    for (i, &link) in comp.links_flat[lb..lb + ll].iter().enumerate() {
        out.link_used[link] = ca.link_used[i];
    }
}

fn allocate(input: &AllocInput, method: Method) -> Allocation {
    let (spec, topo) = (input.spec, input.topo);
    let comp = &topo.comp;
    let mut out = Allocation {
        loads: vec![
            LoadResult {
                id: 0,
                granted: 0,
                wait: Wait::None,
            };
            input.loads.len()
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
        input.loads,
        &mut counts,
        &mut offsets,
        &mut cursors,
        &mut scratch_loads,
        &mut scratch_pos,
        &mut out.loads,
    );
    for c in 0..comp.comp_count {
        let (s, e) = (offsets[c], offsets[c + 1]);
        let ca = allocate_component(
            spec,
            comp,
            c,
            method,
            &scratch_loads[s..e],
            |i| input.source_avail[i],
            |i| input.store_avail[i],
            |i| input.store_room[i],
        );
        scatter_component(comp, c, &ca, &scratch_pos[s..e], &mut out);
    }
    out
}
