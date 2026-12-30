//! Allocation layer: pure data in, pure data out. Swap [`Allocator`] to change the
//! algorithm; settlement and callers do not care how the answer was found.

use crate::route::Method;
use crate::topology::Topology;
use crate::types::*;

/// Why a load received nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wait {
    /// Load was granted and is not waiting.
    None,
    /// Terminal or segment status blocked this load.
    Status(TermStatus),
    /// The load's own port is smaller than its demand.
    PortLimit,
    /// Sources cannot deliver a whole batch.
    SourceShort,
    /// This link (cable or transformer, by index) is the saturated bottleneck.
    Link(usize),
    /// No usable residual path reaches this load from any available supply.
    NoPath,
}

/// Allocation outcome for a single load request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LoadResult {
    /// Request identifier copied from [`LoadReq::id`].
    pub id: usize,
    /// Power granted to this load (`demand` when satisfied, `0` when waiting).
    pub granted: Power,
    /// Blocking reason when ungranted, or [`Wait::None`] when satisfied.
    pub wait: Wait,
}

/// Inputs passed to an [`Allocator`] for one allocation pass.
pub struct AllocInput<'a> {
    /// Grid specification describing nodes, links, sources, and stores.
    pub spec: &'a GridSpec,
    /// Precomputed topology and terminal statuses for `spec`.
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

/// Output of one allocation pass: load grants, terminal rates, and link flows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Allocation {
    /// Per-load results matching the order of [`AllocInput::loads`].
    pub loads: Vec<LoadResult>,
    /// Power drawn from each source, indexed like [`GridSpec::sources`].
    pub source_out: Vec<Power>,
    /// Discharge power drawn from each store, indexed like [`GridSpec::stores`].
    pub store_out: Vec<Power>,
    /// Charging power sent into each store, indexed like [`GridSpec::stores`].
    pub store_in: Vec<Power>,
    /// Power carried across each link, indexed like [`GridSpec::links`].
    pub link_used: Vec<Power>,
}

/// Strategy trait for dividing available power among prioritized load requests.
pub trait Allocator: Send + Sync {
    /// Computes an [`Allocation`] for `input` without mutating external state.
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

    /// Allow exact component isolation and paged bus allocation. The default
    /// preserves external strategies, even when they allow star windows.
    fn supports_scheduled_flow(&self) -> bool {
        false
    }

    /// Also allow grouping multiple sources by stable priority on a path
    /// or cycle. Only valid for the same signed residual flow semantics.
    fn supports_multi_source_windows(&self) -> bool {
        false
    }

    /// Allow ordered multi-source routing on undirected trees. This requires
    /// signed residuals, whole batches and the same failure order as FlowAllocator.
    fn supports_ranked_trees(&self) -> bool {
        false
    }

    /// 允许逐连通块复用完整残量求解的决策。包括供给优先级、充电、停电原因
    /// 在内的行为须与 FlowAllocator 一致，且分配调用本身没有副作用。
    fn supports_component_windows(&self) -> bool {
        false
    }

    /// Opt in to summing unsigned shortest-path reservations when no
    /// request on a simple cable ring or path needs a detour.
    fn supports_greedy_line(&self) -> bool {
        false
    }

    /// Allow exact single-source shortest-path aggregation and reuse of the
    /// same grants when cutting or restoring a proven redundant cable.
    /// Star and radial equivalence alone does not imply mesh equivalence.
    fn supports_mesh_windows(&self) -> bool {
        false
    }
}

/// Loads in order, each by shortest path, whole batch or nothing.
pub struct GreedyAllocator;

/// Maximize grants in load priority order, taking whole batches only.
///
/// A supply is exhausted or has no residual path before the next one is
/// tried. Once cut off, it stays cut off for this load: augmenting paths
/// from other supplies cannot enter the set unable to reach that load.
/// Thus a failed batch has no feasible routing with earlier grants fixed.
/// Lower priority batches never displace a higher priority grant.
pub struct FlowAllocator;

impl Allocator for GreedyAllocator {
    fn supports_greedy_line(&self) -> bool {
        true
    }

    fn allocate(&self, input: &AllocInput) -> Allocation {
        crate::solve::allocate(input, Method::Greedy)
    }
}

impl Allocator for FlowAllocator {
    fn supports_independent_networks(&self) -> bool {
        true
    }

    fn allocate(&self, input: &AllocInput) -> Allocation {
        crate::solve::allocate(input, Method::Flow)
    }

    fn supports_flow_windows(&self) -> bool {
        true
    }

    fn supports_scheduled_flow(&self) -> bool {
        true
    }

    fn supports_multi_source_windows(&self) -> bool {
        true
    }

    fn supports_ranked_trees(&self) -> bool {
        true
    }

    fn supports_component_windows(&self) -> bool {
        true
    }

    fn supports_mesh_windows(&self) -> bool {
        true
    }
}
