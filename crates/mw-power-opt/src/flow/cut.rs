//! 从 `flow` 拆出：`cut`、`push`。

use super::*;

// Search from the receiving node to reproduce the public allocator's stable
// path order. During charging, flow stores absolute reservations instead.
pub(crate) fn push(
    net: &Network,
    flow: &mut [i128],
    from: usize,
    to: usize,
    cap: Power,
    charge: bool,
) -> Power {
    if from == to || cap == 0 {
        return cap;
    }
    let mut parent = vec![None; net.adj.len()];
    let mut queue = Vec::new();
    let mut moved = 0;
    while moved < cap {
        parent.fill(None);
        queue.clear();
        parent[to] = Some(Arc::default());
        queue.push(to);
        let mut head = 0;
        let room = |a: &Arc| {
            net.limit(a.edge, a.sign)
                - if charge {
                    flow[a.edge]
                } else {
                    flow[a.edge] * a.sign
                }
        };
        while head < queue.len() && parent[from].is_none() {
            let u = queue[head];
            head += 1;
            for a in &net.adj[u] {
                let rev = Arc {
                    to: u,
                    edge: a.edge,
                    sign: -a.sign,
                };
                if parent[a.to].is_none() && room(&rev) > 0 {
                    parent[a.to] = Some(rev);
                    queue.push(a.to);
                }
            }
        }
        if parent[from].is_none() {
            break;
        }
        let mut step = i128::from(cap - moved);
        let mut at = from;
        while at != to {
            let a = parent[at].unwrap();
            step = step.min(room(&a));
            at = a.to;
        }
        at = from;
        while at != to {
            let a = parent[at].unwrap();
            flow[a.edge] += if charge { step } else { a.sign * step };
            at = a.to;
        }
        moved += step as Power;
    }
    moved
}

impl State {
    pub(super) fn cut(&self, net: &Network, load: usize) -> Wait {
        // Reachable from any non-exhausted supply (source side of a minimum cut).
        let mut seen = vec![false; net.adj.len()];
        let mut queue = Vec::new();
        for (k, s) in net.supplies.iter().enumerate() {
            if net.spare(&self.out, k) > 0 && !seen[s.node] {
                queue.push(s.node);
                seen[s.node] = true;
            }
        }
        let mut head = 0;
        while head < queue.len() {
            let u = queue[head];
            head += 1;
            for a in &net.adj[u] {
                if !seen[a.to] && self.flow[a.edge] * a.sign < net.limit(a.edge, a.sign) {
                    seen[a.to] = true;
                    queue.push(a.to);
                }
            }
        }
        let mut visit = vec![false; net.adj.len()];
        queue.clear();
        queue.push(load);
        visit[load] = true;
        let mut link = None;
        while let Some(u) = queue.pop() {
            for a in &net.adj[u] {
                if seen[a.to] {
                    link = Some(link.map_or(a.edge, |j: usize| j.min(a.edge)));
                } else if !visit[a.to] {
                    visit[a.to] = true;
                    queue.push(a.to);
                }
            }
        }
        if let Some(edge) = link {
            Wait::Link(edge)
        } else if net.supplies.iter().any(|s| visit[s.node]) {
            Wait::SourceShort
        } else {
            Wait::NoPath
        }
    }
}
