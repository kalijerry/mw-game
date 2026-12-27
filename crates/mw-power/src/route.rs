//! Power paths in stable link order. Search starts at the load and ends at
//! a supply. Each link has one capacity shared by both directions.

mod reason;
mod search;

use crate::components::{Components, Graph};
use crate::{GridSpec, LinkKind, Power, Topology, Wait};
use search::Search;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Method {
    /// One shortest path per supply. Existing reservations stay fixed.
    Greedy,
    /// Shortest augmenting paths, including reversals of earlier paths.
    Flow,
    /// Try parallel paths, but never reverse a load to charge a store.
    Charging,
}

/// Why a push moved less than it was asked to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Cut {
    /// This link is full.
    Link(usize),
    /// No link leads there.
    NoPath,
    /// Ask [`Routes::reason`] before the batch is finished. Finding the link takes a
    /// walk along the whole path, and only the last failure of a batch is ever told.
    Ask,
}

pub(crate) struct Routes<'a> {
    graph: Graph<'a>,
    method: Method,
    directed: bool,
    components: Components,
    // Last saturated tree edge, valid for the current load until flow changes.
    cut: Option<(usize, usize)>,
    // Filled lazily, independently on each tree with one remaining supply.
    shortfall: Vec<Wait>,
    shortfall_valid: Vec<bool>,
    // Signed in search direction (a -> b is positive). A reverse residual
    // can reach twice a u64 link capacity, so use i128 for both operations.
    flow: Vec<i128>,
    // Journal at most one entry per link for a tentative batch.
    changed: Vec<bool>,
    undo: Vec<(usize, i128)>,
    /// Predecessors along the unique paths of trees.
    parent: Vec<(usize, usize)>,
    /// Searches over links with room left, and over all links.
    open: Search,
    wired: Search,
    /// The failure behind the last [`Cut::Ask`], and its reason once looked up.
    asked: Option<(usize, usize)>,
    reason: Option<usize>,
    /// 查找走过的步数，用来判断这张网对逐请求查找是否太贵。
    pub(crate) spent: u64,
    /// Search from scratch every time, to compare against.
    #[cfg(test)]
    afresh: bool,
}

impl<'a> Routes<'a> {
    pub(crate) fn new(spec: &'a GridSpec, topo: &Topology, method: Method) -> Self {
        Self::from_graph(Graph::new(spec, topo), topo.directed, method)
    }

    pub(crate) fn owned(spec: &GridSpec, topo: &Topology) -> Routes<'static> {
        Routes::from_graph(
            Graph::new(spec, topo).into_owned(),
            topo.directed,
            Method::Flow,
        )
    }

    fn from_graph(graph: Graph<'a>, directed: bool, method: Method) -> Self {
        let links = graph.links.len();
        let nodes = graph.adj.len();
        Self {
            spent: 0,
            #[cfg(test)]
            afresh: false,
            components: Components::new(&graph.adj),
            cut: None,
            shortfall: Vec::new(),
            shortfall_valid: Vec::new(),
            graph,
            method,
            directed,
            flow: vec![0; links],
            changed: vec![false; links],
            undo: Vec::new(),
            parent: vec![(0, 0); nodes],
            open: Search::default(),
            wired: Search::default(),
            asked: None,
            reason: None,
        }
    }

    /// 上一轮已交付，复用接线、连通块与搜索缓冲，但不继承任何流量或可达性。
    pub(crate) fn reset(&mut self) {
        debug_assert!(self.undo.is_empty());
        self.spent = 0;
        self.method = Method::Flow;
        self.flow.fill(0);
        self.shortfall_valid.fill(false);
        self.open.restart();
        self.wired.restart();
    }

    pub(crate) fn finish_batch(&mut self, accepted: bool) {
        self.cut = None;
        (self.asked, self.reason) = (None, None);
        let mut undo = std::mem::take(&mut self.undo);
        for (edge, old) in undo.drain(..) {
            self.changed[edge] = false;
            if !accepted {
                self.set_flow(edge, old);
            }
        }
        self.undo = undo;
    }

    pub(crate) fn begin_charging(&mut self) {
        if self.method == Method::Flow {
            self.method = Method::Charging;
            self.open.restart();
        }
    }

    /// The running search stands until some link fills up or gets room again.
    fn set_flow(&mut self, edge: usize, flow: i128) {
        let link = &self.graph.links[edge];
        let (a, b) = (link.a, link.b);
        let full = |r: &Self| (r.room(edge, a) == 0, r.room(edge, b) == 0);
        let before = full(self);
        self.flow[edge] = flow;
        if before != full(self) {
            self.open.restart();
        }
    }

    pub(crate) fn usage(&self) -> Vec<Power> {
        self.flow
            .iter()
            .map(|f| f.unsigned_abs() as Power)
            .collect()
    }

    fn direction(&self, edge: usize, from: usize) -> i128 {
        if self.graph.links[edge].a == from {
            1
        } else {
            -1
        }
    }

    /// Whether a one-way valve blocks a search step from `from` across `edge`. The search
    /// runs from the load to the supply, so power crosses the valve against the step:
    /// stepping out of side `a` would send power from `b` to `a`.
    fn against_valve(&self, edge: usize, from: usize) -> bool {
        let link = &self.graph.links[edge];
        link.kind == LinkKind::Diode && link.a == from
    }

    fn room(&self, edge: usize, from: usize) -> i128 {
        if self.against_valve(edge, from) {
            // Only earlier forward flow can be taken back, and only when reversals are allowed.
            return if self.method == Method::Flow {
                -self.flow[edge]
            } else {
                0
            };
        }
        let taken = if self.method == Method::Flow {
            self.flow[edge] * self.direction(edge, from)
        } else {
            self.flow[edge].abs()
        };
        i128::from(self.graph.links[edge].capacity) - taken
    }

    fn search(&mut self, from: usize, to: usize) -> bool {
        #[cfg(test)]
        if self.afresh {
            self.open.restart();
            self.wired.restart();
        }
        // Borrowed apart from the rest, which decides what can be crossed.
        let mut open = std::mem::take(&mut self.open);
        let (found, visited) =
            open.reach(&self.graph.adj, from, to, |edge, n| self.room(edge, n) != 0);
        self.open = open;
        self.spent += visited;
        found
    }

    pub(crate) fn root(&self, node: usize) -> usize {
        self.components.root(self.graph.index(node))
    }

    fn step(&self, tree: bool, at: usize) -> (usize, usize) {
        if tree {
            self.parent[at]
        } else {
            self.open.step(at)
        }
    }

    /// Take up to cap. Every augmentation preserves net draw and delivery at
    /// intermediate nodes, including terminals of earlier accepted batches.
    pub(crate) fn push(&mut self, from: usize, to: usize, cap: Power) -> (Power, Option<Cut>) {
        self.spent += 1;
        if from == to {
            self.cut = None;
            return (cap, None);
        }
        let (from, to) = (self.graph.index(from), self.graph.index(to));
        if self.components.root(from) != self.components.root(to) {
            return (0, Some(Cut::NoPath));
        }
        let tree = self.components.tree(from);
        if tree {
            if let Some((previous, edge)) = self.cut {
                let link = self.graph.links[edge];
                if previous == from && self.components.crosses(from, to, edge, link.a, link.b) {
                    return (0, Some(Cut::Link(edge)));
                }
            }
            self.components.path(from, to, &mut self.parent);
        }
        let mut moved = 0;
        while moved < cap {
            if !tree && !self.search(from, to) {
                return (moved, Some(self.stopped(from, to)));
            }
            let mut amount = i128::from(cap - moved);
            let mut limit = None;
            let mut at = to;
            while at != from {
                self.spent += 1;
                let (prev, edge) = self.step(tree, at);
                let room = self.room(edge, prev);
                if room <= amount {
                    amount = room;
                    limit = Some(edge);
                }
                at = prev;
            }
            // On a unique path the first saturated edge from the load
            // explains every further supply beyond that cut.
            if tree {
                self.cut = limit.map(|edge| (from, edge));
                if amount == 0 {
                    return (moved, limit.map(Cut::Link));
                }
            }
            // An open question is about the flow before this change.
            self.reason();
            at = to;
            while at != from {
                let (prev, edge) = self.step(tree, at);
                let old = self.flow[edge];
                if !self.changed[edge] {
                    self.changed[edge] = true;
                    self.undo.push((edge, old));
                }
                let new = if self.method == Method::Flow {
                    old + amount * self.direction(edge, prev)
                } else {
                    old.abs() + amount
                };
                // No search ever enters a tree.
                if tree {
                    self.flow[edge] = new;
                } else {
                    self.set_flow(edge, new);
                }
                at = prev;
            }
            moved += amount as Power;
            if (tree || self.method == Method::Greedy) && moved < cap {
                return (moved, limit.map(Cut::Link));
            }
        }
        (moved, None)
    }
}

#[cfg(test)]
mod tests;
