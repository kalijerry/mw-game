//! Goes through the loads in order and debits their ports.

use crate::alloc::{AllocInput, LoadResult, Wait};
use crate::types::*;
use std::collections::BTreeMap;

// The first port at a node is normally its only one. Put secondary ports
// and very sparse requests in the ordered map, preserving (node, seq) keys.
pub(crate) struct Ports {
    first: Vec<Option<(u32, Power)>>,
    other: BTreeMap<(usize, u32), Power>,
}

impl Ports {
    /// Expects nodes numbered below `slots`. Any other node still works, slower.
    pub(crate) fn new(slots: usize) -> Self {
        Self {
            first: vec![None; slots],
            other: BTreeMap::new(),
        }
    }

    /// Reuses existing capacity for a new batch covering `slots` nodes.
    pub(crate) fn reset(&mut self, slots: usize) {
        if self.first.len() < slots {
            self.first.resize(slots, None);
        }
        self.first[..slots].fill(None);
        self.other.clear();
    }

    /// What `port` on the node numbered `slot` can still take.
    pub(crate) fn left(&mut self, slot: usize, port: Port) -> &mut Power {
        if let Some(first) = self.first.get_mut(slot) {
            let (seq, remaining) = first.get_or_insert_with(|| (port.seq, port.capacity()));
            if *seq == port.seq {
                return remaining;
            }
        }
        self.other
            .entry((port.node, port.seq))
            .or_insert_with(|| port.capacity())
    }
}

/// Port budgets span requests sharing (node, seq), even if a later request
/// has a different width. Debit only fully delivered batches.
pub(crate) fn serve(input: &AllocInput, dispatch: impl FnMut(&LoadReq) -> Wait) -> Vec<LoadResult> {
    let nodes = input.spec.nodes;
    let dense = nodes <= input.loads.len().saturating_mul(4);
    serve_at(input, if dense { nodes } else { 0 }, |node| node, dispatch)
}

/// Like [`serve`], for a caller that numbers the nodes in service below `slots`.
pub(crate) fn serve_at(
    input: &AllocInput,
    slots: usize,
    slot: impl Fn(usize) -> usize,
    mut dispatch: impl FnMut(&LoadReq) -> Wait,
) -> Vec<LoadResult> {
    let mut ports = Ports::new(slots);
    let mut results = Vec::with_capacity(input.loads.len());
    for load in input.loads {
        let status = input.topo.load_status(load);
        let wait = if status != TermStatus::Ok {
            Wait::Status(status)
        } else {
            let left = ports.left(slot(load.port.node), load.port);
            if load.demand > *left {
                Wait::PortLimit
            } else if load.demand == 0 {
                Wait::None
            } else {
                let reason = dispatch(load);
                if reason == Wait::None {
                    *left -= load.demand;
                }
                reason
            }
        };
        results.push(LoadResult {
            id: load.id,
            granted: if wait == Wait::None { load.demand } else { 0 },
            wait,
        });
    }
    results
}
