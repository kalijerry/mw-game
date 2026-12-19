//! Per-component allocation engine shared by serial, cached, and parallel dispatch.

use crate::alloc::{LoadResult, Wait};
use crate::component::{ComponentGraph, Supply};
use crate::route::{Method, PushMiss, Routes};
use crate::tree::TreeRouter;
use crate::types::*;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default)]
pub(crate) struct CompAllocation {
    pub(crate) loads: Vec<LoadResult>,
    pub(crate) source_out: Vec<Power>,
    pub(crate) store_out: Vec<Power>,
    pub(crate) store_in: Vec<Power>,
    pub(crate) link_used: Vec<Power>,
}

enum CompRouter<'a> {
    Tree(TreeRouter<'a>),
    Graph(Routes<'a>),
}

impl CompRouter<'_> {
    fn begin_load(&mut self) {
        if let Self::Graph(r) = self {
            r.begin_load();
        }
    }
    fn push(&mut self, from: usize, to: usize, cap: Power) -> (Power, PushMiss) {
        match self {
            Self::Tree(r) => {
                let (m, lim) = r.push(from, to, cap);
                (m, lim.map_or(PushMiss::None, PushMiss::Edge))
            }
            Self::Graph(r) => r.push(from, to, cap),
        }
    }
    fn blocked(&mut self, from: usize, to: usize) -> Option<usize> {
        match self {
            Self::Tree(_) => None,
            Self::Graph(r) => r.blocked(from, to),
        }
    }
    fn finish_batch(&mut self, accepted: bool) {
        match self {
            Self::Tree(r) => r.finish_batch(accepted),
            Self::Graph(r) => r.finish_batch(accepted),
        }
    }
    fn begin_charging(&mut self) {
        match self {
            Self::Tree(r) => r.begin_charging(),
            Self::Graph(r) => r.begin_charging(),
        }
    }
    fn write_usage(&mut self, out: &mut [Power]) {
        match self {
            Self::Tree(r) => r.write_usage(out),
            Self::Graph(r) => r.write_usage(out),
        }
    }
}

fn active_links(len: usize) -> (usize, Vec<usize>) {
    let next = (1..=len)
        .map(|i| if i < len { i } else { usize::MAX })
        .collect();
    (if len > 0 { 0 } else { usize::MAX }, next)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn allocate_component(
    spec: &GridSpec,
    comp: &ComponentGraph,
    c: usize,
    method: Method,
    loads: &[LoadReq],
    source_avail: impl Fn(usize) -> Power,
    store_avail: impl Fn(usize) -> Power,
    store_room: impl Fn(usize) -> Power,
) -> CompAllocation {
    let (sb, sl) = comp.comp_sources[c];
    let (tb, tl) = comp.comp_stores[c];
    let (ub, ul) = comp.comp_supplies[c];
    let (_, ll) = comp.comp_links[c];
    let (sources_s, stores_s, supplies_s) = (
        &comp.sources_flat[sb..sb + sl],
        &comp.stores_flat[tb..tb + tl],
        &comp.supplies_flat[ub..ub + ul],
    );
    let mut out = CompAllocation {
        loads: Vec::with_capacity(loads.len()),
        source_out: vec![0; sl],
        store_out: vec![0; tl],
        store_in: vec![0; tl],
        link_used: vec![0; ll],
    };
    if loads.is_empty() && tl == 0 {
        return out;
    }
    let (mut supply_left, mut supply_local, mut term_pos, mut src_slots) = (
        Vec::with_capacity(ul),
        Vec::with_capacity(ul),
        Vec::with_capacity(ul),
        Vec::with_capacity(sl),
    );
    let mut src_cursor = 0usize;
    for (slot, &sup) in supplies_s.iter().enumerate() {
        match sup {
            Supply::Source(i) => {
                let s = &spec.sources[i];
                supply_left.push(source_avail(i).min(s.max_output).min(s.port.capacity()));
                supply_local.push(comp.local_node[s.port.node]);
                term_pos.push(src_cursor);
                src_slots.push(slot);
                src_cursor += 1;
            }
            Supply::Store(i) => {
                let s = &spec.stores[i];
                supply_left.push(store_avail(i).min(s.port.capacity()));
                supply_local.push(comp.local_node[s.port.node]);
                term_pos.push(stores_s.binary_search(&i).expect("store in comp"));
            }
        }
    }
    let (mut active_head, mut next) = active_links(ul);
    let mut router = if comp.is_tree[c] {
        CompRouter::Tree(TreeRouter::new(spec, comp, c, method))
    } else {
        CompRouter::Graph(Routes::new(spec, comp, c, method))
    };
    let mut trial = Vec::new();
    let mut port_left: BTreeMap<(usize, u32), Power> = BTreeMap::new();
    for load in loads {
        let mut res = LoadResult {
            id: load.id,
            granted: 0,
            wait: Wait::None,
        };
        if load.demand
            > *port_left
                .entry((load.port.node, load.port.seq))
                .or_insert(load.port.capacity())
        {
            res.wait = Wait::PortLimit;
        } else if load.demand > 0 && ul == 0 {
            res.wait = Wait::NoPath;
        } else if load.demand > 0 {
            router.begin_load();
            trial.clear();
            let from = comp.local_node[load.port.node];
            let (mut need, mut last_limit, mut last_fail) = (load.demand, None, None);
            let (mut prev, mut cur) = (usize::MAX, active_head);
            while cur != usize::MAX && need > 0 {
                let have = supply_left[cur];
                if have == 0 {
                    let nxt = next[cur];
                    if prev == usize::MAX {
                        active_head = nxt;
                    } else {
                        next[prev] = nxt;
                    }
                    cur = nxt;
                    continue;
                }
                let to = supply_local[cur];
                let (moved, miss) = router.push(from, to, have.min(need));
                if moved > 0 {
                    trial.push((cur, moved));
                    need -= moved;
                }
                if moved == 0 || miss != PushMiss::None {
                    match miss {
                        PushMiss::Edge(e) => {
                            last_limit = Some(e);
                            last_fail = None;
                        }
                        PushMiss::Deferred | PushMiss::None => {
                            last_limit = None;
                            last_fail = Some(to);
                        }
                    }
                }
                prev = cur;
                cur = next[cur];
            }
            if need == 0 {
                router.finish_batch(true);
                for &(slot, moved) in &trial {
                    supply_left[slot] -= moved;
                    match supplies_s[slot] {
                        Supply::Source(_) => out.source_out[term_pos[slot]] += moved,
                        Supply::Store(_) => out.store_out[term_pos[slot]] += moved,
                    }
                }
                res.granted = load.demand;
                *port_left
                    .entry((load.port.node, load.port.seq))
                    .or_default() -= load.demand;
            } else {
                res.wait = if let Some(edge) = last_limit {
                    Wait::Link(edge)
                } else if let Some(to) = last_fail {
                    router.blocked(from, to).map_or(Wait::NoPath, Wait::Link)
                } else {
                    Wait::SourceShort
                };
                router.finish_batch(false);
            }
        }
        out.loads.push(res);
    }
    if tl > 0 && sl > 0 {
        router.begin_charging();
        let (mut src_head, mut src_next) = active_links(sl);
        for (st_pos, &si) in stores_s.iter().enumerate() {
            let store = &spec.stores[si];
            let mut want = store_room(si).min(store.port.capacity());
            if want == 0 {
                continue;
            }
            let from = comp.local_node[store.port.node];
            let (mut prev, mut cur) = (usize::MAX, src_head);
            while cur != usize::MAX && want > 0 {
                let slot = src_slots[cur];
                let have = supply_left[slot];
                if have == 0 {
                    let nxt = src_next[cur];
                    if prev == usize::MAX {
                        src_head = nxt;
                    } else {
                        src_next[prev] = nxt;
                    }
                    cur = nxt;
                    continue;
                }
                let src_idx = sources_s[cur];
                if spec.sources[src_idx].kind == SourceKind::Free || store.charge == ChargeMode::Any
                {
                    let (moved, _) = router.push(from, supply_local[slot], have.min(want));
                    router.finish_batch(true);
                    supply_left[slot] -= moved;
                    out.source_out[cur] += moved;
                    want -= moved;
                    out.store_in[st_pos] += moved;
                }
                prev = cur;
                cur = src_next[cur];
            }
        }
    }
    router.write_usage(&mut out.link_used);
    out
}
