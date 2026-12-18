//! Allocation layer: pure data in, pure data out. Swap [`Allocator`] to change the
//! algorithm; settlement and callers do not care how the answer was found.

use crate::topology::Topology;
use crate::types::*;
use std::collections::VecDeque;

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

pub trait Allocator {
    fn allocate(&self, input: &AllocInput) -> Allocation;
}

/// Loads in order, each by shortest path, whole batch or nothing.
pub struct GreedyAllocator;

#[derive(Clone, Copy)]
enum Supply {
    Source(usize),
    Store(usize),
}

#[derive(Clone)]
struct Left {
    link: Vec<Power>,
    source: Vec<Power>,
    store: Vec<Power>,
}

type Adj = Vec<Vec<(usize, usize)>>;

fn shortest(
    adj: &Adj,
    left: &[Power],
    from: usize,
    to: usize,
    respect: bool,
) -> Option<Vec<usize>> {
    let mut prev: Vec<Option<(usize, usize)>> = vec![None; adj.len()];
    let mut seen = vec![false; adj.len()];
    let mut queue = VecDeque::from([from]);
    seen[from] = true;
    while let Some(n) = queue.pop_front() {
        if n == to {
            break;
        }
        for &(edge, other) in &adj[n] {
            if !seen[other] && (!respect || left[edge] > 0) {
                seen[other] = true;
                prev[other] = Some((n, edge));
                queue.push_back(other);
            }
        }
    }
    if !seen[to] {
        return None;
    }
    let mut path = Vec::new();
    let mut at = to;
    while let Some((p, e)) = prev[at] {
        path.push(e);
        at = p;
    }
    path.reverse();
    Some(path)
}

/// Move up to `cap` along the path; returns what moved and the link that limited it.
fn push(adj: &Adj, left: &mut Left, from: usize, to: usize, cap: Power) -> (Power, Option<usize>) {
    let Some(path) = shortest(adj, &left.link, from, to, true) else {
        let blocked = shortest(adj, &left.link, from, to, false)
            .and_then(|p| p.into_iter().find(|&e| left.link[e] == 0));
        return (0, blocked);
    };
    let room = path
        .iter()
        .map(|&e| left.link[e])
        .min()
        .unwrap_or(Power::MAX);
    let moved = room.min(cap);
    let limit = path
        .iter()
        .copied()
        .find(|&e| left.link[e] == room)
        .filter(|_| room < cap);
    for e in path {
        left.link[e] -= moved;
    }
    (moved, limit)
}

impl Allocator for GreedyAllocator {
    fn allocate(&self, input: &AllocInput) -> Allocation {
        let (spec, topo) = (input.spec, input.topo);
        let mut adj: Adj = vec![Vec::new(); spec.nodes];
        for (i, link) in spec.links.iter().enumerate() {
            if topo.link_usable(link) {
                adj[link.a].push((i, link.b));
                adj[link.b].push((i, link.a));
            }
        }
        let capped = |avail: Power, max: Power, port: &Port, ok: bool| {
            if ok {
                avail.min(max).min(port.capacity())
            } else {
                0
            }
        };
        let mut left = Left {
            link: spec.links.iter().map(|l| l.capacity).collect(),
            source: spec
                .sources
                .iter()
                .enumerate()
                .map(|(i, s)| {
                    capped(
                        input.source_avail[i],
                        s.max_output,
                        &s.port,
                        topo.source_status[i] == TermStatus::Ok,
                    )
                })
                .collect(),
            store: spec
                .stores
                .iter()
                .enumerate()
                .map(|(i, s)| {
                    capped(
                        input.store_avail[i],
                        Power::MAX,
                        &s.port,
                        topo.store_status[i] == TermStatus::Ok,
                    )
                })
                .collect(),
        };
        let initial = left.clone();
        let mut order: Vec<(u8, usize, Supply)> = Vec::new();
        order.extend(
            spec.sources
                .iter()
                .enumerate()
                .map(|(i, s)| (s.priority, i, Supply::Source(i))),
        );
        order.extend(
            spec.stores
                .iter()
                .enumerate()
                .map(|(i, s)| (s.priority, i + spec.sources.len(), Supply::Store(i))),
        );
        order.sort_by_key(|o| (o.0, o.1));

        let mut loads = Vec::new();
        for load in input.loads {
            let status = topo.load_status(load);
            let mut result = LoadResult {
                id: load.id,
                granted: 0,
                wait: Wait::None,
            };
            if status != TermStatus::Ok {
                result.wait = Wait::Status(status);
            } else if load.demand > load.port.capacity() {
                result.wait = Wait::PortLimit;
            } else if load.demand > 0 {
                let backup = left.clone();
                let mut need = load.demand;
                let mut wait = Wait::SourceShort;
                for &(_, _, supply) in &order {
                    if need == 0 {
                        break;
                    }
                    let (node, have) = match supply {
                        Supply::Source(i) => (spec.sources[i].port.node, left.source[i]),
                        Supply::Store(i) => (spec.stores[i].port.node, left.store[i]),
                    };
                    if have == 0 {
                        continue;
                    }
                    let (moved, blocked) =
                        push(&adj, &mut left, load.port.node, node, have.min(need));
                    match supply {
                        Supply::Source(i) => left.source[i] -= moved,
                        Supply::Store(i) => left.store[i] -= moved,
                    }
                    need -= moved;
                    if moved == 0 || blocked.is_some() {
                        wait = blocked.map_or(Wait::NoPath, Wait::Link);
                    }
                }
                if need == 0 {
                    result.granted = load.demand;
                } else {
                    left = backup;
                    result.wait = wait;
                }
            }
            loads.push(result);
        }

        // Surplus charges stores, lowest index first. Stores never feed stores.
        let mut store_in = vec![0; spec.stores.len()];
        for (i, store) in spec.stores.iter().enumerate() {
            if topo.store_status[i] != TermStatus::Ok {
                continue;
            }
            let mut want = input.store_room[i].min(store.port.capacity());
            for &(_, _, supply) in &order {
                let Supply::Source(s) = supply else { continue };
                let allowed =
                    spec.sources[s].kind == SourceKind::Free || store.charge == ChargeMode::Any;
                if want == 0 || left.source[s] == 0 || !allowed {
                    continue;
                }
                let cap = left.source[s].min(want);
                let (moved, _) = push(
                    &adj,
                    &mut left,
                    store.port.node,
                    spec.sources[s].port.node,
                    cap,
                );
                left.source[s] -= moved;
                want -= moved;
                store_in[i] += moved;
            }
        }
        Allocation {
            loads,
            source_out: initial
                .source
                .iter()
                .zip(&left.source)
                .map(|(a, b)| a - b)
                .collect(),
            store_out: initial
                .store
                .iter()
                .zip(&left.store)
                .map(|(a, b)| a - b)
                .collect(),
            store_in,
            link_used: spec
                .links
                .iter()
                .zip(&left.link)
                .map(|(l, r)| l.capacity - r)
                .collect(),
        }
    }
}
