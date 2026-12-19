//! Exact HLD + i128 lazy segment tree router for tree components.

use crate::component::ComponentGraph;
use crate::route::Method;
use crate::types::{GridSpec, Power};

const INF: i128 = i128::MAX / 4;

#[derive(Clone, Copy)]
struct Seg {
    ql: usize,
    qr: usize,
    up: bool,
}

pub(crate) struct TreeRouter<'a> {
    spec: &'a GridSpec,
    comp: &'a ComponentGraph,
    tree_base: usize,
    link_base: usize,
    n_edges: usize,
    size: usize,
    method: Method,
    min_up: Vec<i128>,
    min_down: Vec<i128>,
    lazy: Vec<i128>,
    segs: Vec<Seg>,
    down_segs: Vec<Seg>,
    undo: Vec<(usize, usize, Power)>,
}

impl<'a> TreeRouter<'a> {
    pub(crate) fn new(
        spec: &'a GridSpec,
        comp: &'a ComponentGraph,
        c: usize,
        method: Method,
    ) -> Self {
        let len = comp.tree_len[c];
        let (link_base, tree_base) = (comp.comp_links[c].0, comp.tree_offset[c]);
        let n_edges = len.saturating_sub(1);
        let size = if n_edges > 0 {
            n_edges.next_power_of_two()
        } else {
            0
        };
        let (mut min_up, mut min_down) = (vec![INF; size * 2], vec![INF; size * 2]);
        for i in 0..n_edges {
            let le = comp.edge_at_pos[tree_base + i + 1];
            let cap = i128::from(spec.links[comp.links_flat[link_base + le]].capacity);
            min_up[size + i] = cap;
            min_down[size + i] = cap;
        }
        let mut r = Self {
            spec,
            comp,
            tree_base,
            link_base,
            n_edges,
            size,
            method,
            min_up,
            min_down,
            lazy: vec![0; size * 2],
            segs: Vec::new(),
            down_segs: Vec::new(),
            undo: Vec::new(),
        };
        r.rebuild();
        r
    }

    fn rebuild(&mut self) {
        for i in (1..self.size).rev() {
            self.min_up[i] = self.min_up[i * 2].min(self.min_up[i * 2 + 1]);
            self.min_down[i] = self.min_down[i * 2].min(self.min_down[i * 2 + 1]);
        }
    }

    pub(crate) fn begin_charging(&mut self) {
        if self.method != Method::Flow {
            return;
        }
        for i in 1..self.size {
            self.push_down(i, true);
        }
        for i in 0..self.n_edges {
            let rem = self.min_up[self.size + i].min(self.min_down[self.size + i]);
            self.min_up[self.size + i] = rem;
            self.min_down[self.size + i] = rem;
        }
        self.rebuild();
        self.method = Method::Charging;
    }

    pub(crate) fn finish_batch(&mut self, accepted: bool) {
        if accepted || self.size == 0 {
            self.undo.clear();
            return;
        }
        let s = self.method == Method::Flow;
        while let Some((from, to, moved)) = self.undo.pop() {
            self.decompose(from, to);
            let m = i128::from(moved);
            for i in 0..self.segs.len() {
                let seg = self.segs[i];
                let d = if s && !seg.up { m } else { -m };
                self.range_add(1, (0, self.size - 1), seg, d, s);
            }
        }
    }

    pub(crate) fn write_usage(&mut self, out: &mut [Power]) {
        if self.size == 0 {
            return;
        }
        let s = self.method == Method::Flow;
        for i in 1..self.size {
            self.push_down(i, s);
        }
        for i in 0..self.n_edges {
            let le = self.comp.edge_at_pos[self.tree_base + i + 1];
            let ge = self.comp.links_flat[self.link_base + le];
            let cap = i128::from(self.spec.links[ge].capacity);
            out[le] = (cap - self.min_up[self.size + i]).unsigned_abs() as Power;
        }
    }

    pub(crate) fn push(&mut self, from: usize, to: usize, cap: Power) -> (Power, Option<usize>) {
        if from == to || self.size == 0 {
            return (cap, None);
        }
        self.decompose(from, to);
        let (s, span) = (self.method == Method::Flow, (0, self.size - 1));
        let mut best = i128::from(cap);
        for i in 0..self.segs.len() {
            best = best.min(self.range_min(1, span, self.segs[i], s));
        }
        let limit = if best < i128::from(cap) && self.method != Method::Charging {
            self.find_bottleneck(best, s)
        } else {
            None
        };
        let moved = best as Power;
        if moved > 0 {
            let m = i128::from(moved);
            for i in 0..self.segs.len() {
                let seg = self.segs[i];
                let d = if s && !seg.up { -m } else { m };
                self.range_add(1, span, seg, d, s);
            }
            if self.method != Method::Charging {
                self.undo.push((from, to, moved));
            }
        }
        (moved, limit)
    }

    fn find_bottleneck(&mut self, target: i128, s: bool) -> Option<usize> {
        let span = (0, self.size - 1);
        for i in 0..self.segs.len() {
            if let Some(leaf) = self.find_first(1, span, self.segs[i], target, s) {
                let le = self.comp.edge_at_pos[self.tree_base + leaf + 1];
                return Some(self.comp.links_flat[self.link_base + le]);
            }
        }
        None
    }

    fn decompose(&mut self, mut u: usize, mut v: usize) {
        self.segs.clear();
        self.down_segs.clear();
        let b = self.tree_base;
        let (head, depth, pos, par) = (
            &self.comp.head,
            &self.comp.depth,
            &self.comp.pos,
            &self.comp.parent_node,
        );
        while head[b + u] != head[b + v] {
            if depth[b + head[b + u]] >= depth[b + head[b + v]] {
                let h = head[b + u];
                self.segs.push(Seg {
                    ql: pos[b + h] - 1,
                    qr: pos[b + u] - 1,
                    up: true,
                });
                u = par[b + h];
            } else {
                let h = head[b + v];
                self.down_segs.push(Seg {
                    ql: pos[b + h] - 1,
                    qr: pos[b + v] - 1,
                    up: false,
                });
                v = par[b + h];
            }
        }
        if u != v {
            let (ql, qr, up) = if depth[b + u] > depth[b + v] {
                (pos[b + v], pos[b + u] - 1, true)
            } else {
                (pos[b + u], pos[b + v] - 1, false)
            };
            self.segs.push(Seg { ql, qr, up });
        }
        self.segs.extend(self.down_segs.iter().rev().copied());
    }

    fn apply_node(&mut self, node: usize, d: i128, s: bool) {
        self.min_up[node] -= d;
        self.min_down[node] += if s { d } else { -d };
        self.lazy[node] += d;
    }

    fn push_down(&mut self, node: usize, s: bool) {
        let d = self.lazy[node];
        if d != 0 {
            self.lazy[node] = 0;
            self.apply_node(node * 2, d, s);
            self.apply_node(node * 2 + 1, d, s);
        }
    }

    fn range_add(&mut self, n: usize, (l, r): (usize, usize), seg: Seg, d: i128, s: bool) {
        if seg.ql <= l && r <= seg.qr {
            return self.apply_node(n, d, s);
        }
        self.push_down(n, s);
        let mid = (l + r) / 2;
        if seg.ql <= mid {
            self.range_add(n * 2, (l, mid), seg, d, s);
        }
        if seg.qr > mid {
            self.range_add(n * 2 + 1, (mid + 1, r), seg, d, s);
        }
        self.min_up[n] = self.min_up[n * 2].min(self.min_up[n * 2 + 1]);
        self.min_down[n] = self.min_down[n * 2].min(self.min_down[n * 2 + 1]);
    }

    fn range_min(&mut self, n: usize, (l, r): (usize, usize), seg: Seg, s: bool) -> i128 {
        if seg.ql <= l && r <= seg.qr {
            return if seg.up {
                self.min_up[n]
            } else {
                self.min_down[n]
            };
        }
        self.push_down(n, s);
        let mid = (l + r) / 2;
        let mut ans = INF;
        if seg.ql <= mid {
            ans = ans.min(self.range_min(n * 2, (l, mid), seg, s));
        }
        if seg.qr > mid {
            ans = ans.min(self.range_min(n * 2 + 1, (mid + 1, r), seg, s));
        }
        ans
    }

    fn find_first(
        &mut self,
        n: usize,
        (l, r): (usize, usize),
        seg: Seg,
        t: i128,
        s: bool,
    ) -> Option<usize> {
        let cur = if seg.up {
            self.min_up[n]
        } else {
            self.min_down[n]
        };
        if r < seg.ql || l > seg.qr || cur > t {
            return None;
        }
        if l == r {
            return Some(l);
        }
        self.push_down(n, s);
        let mid = (l + r) / 2;
        let (a, b) = if seg.up {
            ((n * 2 + 1, (mid + 1, r)), (n * 2, (l, mid)))
        } else {
            ((n * 2, (l, mid)), (n * 2 + 1, (mid + 1, r)))
        };
        self.find_first(a.0, a.1, seg, t, s)
            .or_else(|| self.find_first(b.0, b.1, seg, t, s))
    }
}
