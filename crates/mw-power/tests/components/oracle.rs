//! Independent naive BFS reference solver for differential testing.

use mw_power::*;
use std::collections::BTreeMap;

struct NaiveRoutes<'a> {
    spec: &'a GridSpec,
    adj: Vec<Vec<(usize, usize)>>,
    flow: Vec<i128>,
    undo: Vec<(usize, i128)>,
    mode: u8,
}

impl<'a> NaiveRoutes<'a> {
    fn new(spec: &'a GridSpec, topo: &Topology, mode: u8) -> Self {
        let mut adj = vec![Vec::new(); spec.nodes];
        for (i, l) in spec.links.iter().enumerate() {
            if l.a < spec.nodes && l.b < spec.nodes && topo.link_usable(l) {
                adj[l.a].push((i, l.b));
                adj[l.b].push((i, l.a));
            }
        }
        Self {
            spec,
            adj,
            flow: vec![0; spec.links.len()],
            undo: Vec::new(),
            mode,
        }
    }

    fn room(&self, e: usize, from: usize) -> i128 {
        let dir = if self.spec.links[e].a == from { 1 } else { -1 };
        let taken = if self.mode == 1 {
            self.flow[e] * dir
        } else {
            self.flow[e].abs()
        };
        i128::from(self.spec.links[e].capacity) - taken
    }

    fn bfs(&self, from: usize, to: usize) -> Option<Vec<(usize, usize)>> {
        let mut seen = vec![false; self.spec.nodes];
        let mut par = vec![(0, 0); self.spec.nodes];
        let mut q = vec![from];
        seen[from] = true;
        let mut head = 0;
        while head < q.len() {
            let u = q[head];
            head += 1;
            if u == to {
                let mut path = Vec::new();
                let mut at = to;
                while at != from {
                    let (p, e) = par[at];
                    path.push((p, e));
                    at = p;
                }
                return Some(path);
            }
            for &(e, v) in &self.adj[u] {
                if !seen[v] && self.room(e, u) > 0 {
                    seen[v] = true;
                    par[v] = (u, e);
                    q.push(v);
                }
            }
        }
        None
    }

    fn push(&mut self, from: usize, to: usize, cap: Power) -> Power {
        let mut moved = 0;
        while moved < cap {
            let Some(path) = self.bfs(from, to) else {
                break;
            };
            let mut amt = i128::from(cap - moved);
            for &(p, e) in &path {
                amt = amt.min(self.room(e, p));
            }
            for &(p, e) in &path {
                let old = self.flow[e];
                self.undo.push((e, old));
                let dir = if self.spec.links[e].a == p { 1 } else { -1 };
                self.flow[e] = if self.mode == 1 {
                    old + amt * dir
                } else {
                    old.abs() + amt
                };
            }
            moved += amt as Power;
            if self.mode == 0 && moved < cap {
                break;
            }
        }
        moved
    }

    fn finish(&mut self, ok: bool) {
        if !ok {
            for (e, old) in self.undo.drain(..).rev() {
                self.flow[e] = old;
            }
        } else {
            self.undo.clear();
        }
    }
}

pub(crate) fn oracle_alloc(grid: &Grid, loads: &[LoadReq], greedy: bool) -> Allocation {
    let (spec, topo) = (grid.spec(), grid.topology());
    let mut r = NaiveRoutes::new(spec, topo, if greedy { 0 } else { 1 });
    let mut sources: Vec<Power> = spec
        .sources
        .iter()
        .enumerate()
        .map(|(i, s)| {
            if topo.source_status[i] != TermStatus::Ok {
                0
            } else {
                let avail = match s.kind {
                    SourceKind::Fuel => s.max_output.min(grid.fuel(i)),
                    SourceKind::Free => s.max_output,
                };
                avail.min(s.max_output).min(s.port.capacity())
            }
        })
        .collect();
    let mut stores: Vec<Power> = spec
        .stores
        .iter()
        .enumerate()
        .map(|(i, s)| {
            if topo.store_status[i] != TermStatus::Ok {
                0
            } else {
                grid.stored(i).min(s.port.capacity())
            }
        })
        .collect();
    let mut source_out = vec![0; sources.len()];
    let mut store_out = vec![0; stores.len()];
    let mut store_in = vec![0; stores.len()];
    let mut order: Vec<(u8, usize, bool, usize)> = Vec::new();
    for (i, s) in spec.sources.iter().enumerate() {
        order.push((s.priority, i, true, i));
    }
    for (i, s) in spec.stores.iter().enumerate() {
        order.push((s.priority, i + spec.sources.len(), false, i));
    }
    order.sort_by_key(|o| (o.0, o.1));
    let mut port_left: BTreeMap<(usize, u32), Power> = BTreeMap::new();
    let mut out_loads = Vec::new();
    for l in loads {
        let mut granted = 0;
        let port_ok = l.demand
            <= *port_left
                .entry((l.port.node, l.port.seq))
                .or_insert(l.port.capacity());
        if topo.load_status(l) == TermStatus::Ok && port_ok && l.demand > 0 {
            let mut need = l.demand;
            let mut trial = Vec::new();
            for &(_, _, is_src, idx) in &order {
                if need == 0 {
                    break;
                }
                let (node, have) = if is_src {
                    (spec.sources[idx].port.node, sources[idx])
                } else {
                    (spec.stores[idx].port.node, stores[idx])
                };
                if have == 0 {
                    continue;
                }
                let m = r.push(l.port.node, node, have.min(need));
                if m > 0 {
                    trial.push((is_src, idx, m));
                    need -= m;
                }
            }
            r.finish(need == 0);
            if need == 0 {
                for (is_src, idx, m) in trial {
                    if is_src {
                        sources[idx] -= m;
                        source_out[idx] += m;
                    } else {
                        stores[idx] -= m;
                        store_out[idx] += m;
                    }
                }
                granted = l.demand;
                *port_left.entry((l.port.node, l.port.seq)).or_default() -= l.demand;
            }
        }
        out_loads.push(LoadResult {
            id: l.id,
            granted,
            wait: Wait::None,
        });
    }
    if r.mode == 1 {
        r.mode = 2;
    }
    for (i, st) in spec.stores.iter().enumerate() {
        if topo.store_status[i] != TermStatus::Ok {
            continue;
        }
        let mut want = (st.capacity - grid.stored(i)).min(st.port.capacity());
        for &(_, _, is_src, s) in &order {
            if !is_src || want == 0 || sources[s] == 0 {
                continue;
            }
            if spec.sources[s].kind != SourceKind::Free && st.charge != ChargeMode::Any {
                continue;
            }
            let m = r.push(
                st.port.node,
                spec.sources[s].port.node,
                sources[s].min(want),
            );
            r.finish(true);
            sources[s] -= m;
            source_out[s] += m;
            want -= m;
            store_in[i] += m;
        }
    }
    Allocation {
        loads: out_loads,
        source_out,
        store_out,
        store_in,
        link_used: r
            .flow
            .into_iter()
            .map(|f| f.unsigned_abs() as Power)
            .collect(),
    }
}
