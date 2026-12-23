//! Why a batch cannot be filled: the full link in the way, looked up only when asked.

use super::{Cut, Method, Routes, Search};
use crate::{Power, Wait};

impl Routes<'_> {
    // Called after a failed search. A physically connected supply can
    // explain its bottleneck even if no power can cross it at this instant.
    fn blocked(&mut self, from: usize, to: usize) -> Option<usize> {
        let mut wired = std::mem::replace(&mut self.wired, Search::new(0));
        let (found, visited) = wired.reach(&self.graph.adj, from, to, |edge, n| {
            !self.against_valve(edge, n)
        });
        self.wired = wired;
        self.spent += visited;
        if !found {
            return None;
        }
        let mut limit = None;
        let mut at = to;
        while at != from {
            let (prev, edge) = self.wired.step(at);
            if self.room(edge, prev) == 0 {
                limit = Some(edge);
            }
            at = prev;
        }
        limit
    }

    /// The full link behind the last [`Cut::Ask`], as it stood when that push failed.
    pub(crate) fn reason(&mut self) -> Option<usize> {
        if let Some((from, to)) = self.asked.take() {
            self.reason = self.blocked(from, to);
        }
        self.reason
    }

    /// The answer for a push that cannot reach its supply any more.
    pub(super) fn stopped(&mut self, from: usize, to: usize) -> Cut {
        if self.method != Method::Charging {
            self.asked = Some((from, to));
            if self.directed {
                // With one-way links about, there may be no path to begin with.
                return self.reason().map_or(Cut::NoPath, Cut::Link);
            }
        }
        Cut::Ask
    }

    pub(crate) fn consumed(&mut self, root: usize) {
        if let Some(valid) = self.shortfall_valid.get_mut(root) {
            *valid = false;
        }
    }

    // A sole remaining supply smaller than the batch cannot grant it.
    // On a tree, compute the exact failure for every load in one traversal
    // instead of reserving and rolling back the same partial path each time.
    // At equal minima the edge nearest the load wins. An exact delivery of
    // all remaining power leaves SourceShort, even if it fills the last edge.
    pub(crate) fn shortfall(&mut self, load: usize, supply: usize, have: Power) -> Option<Wait> {
        if load == supply {
            return Some(Wait::SourceShort);
        }
        let (load, supply) = (self.graph.index(load), self.graph.index(supply));
        if !self.components.tree(supply) {
            return None;
        }
        let root = self.components.root(supply);
        if self.shortfall_valid.is_empty() {
            self.shortfall_valid.resize(self.graph.adj.len(), false);
            self.shortfall
                .resize(self.graph.adj.len(), Wait::SourceShort);
        }
        if self.shortfall_valid[root] {
            return Some(self.shortfall[load]);
        }
        self.shortfall_valid[root] = true;
        self.shortfall[supply] = Wait::SourceShort;
        let mut stack = vec![(supply, usize::MAX, i128::from(have))];
        while let Some((node, prev, limit)) = stack.pop() {
            for &(edge, next) in &self.graph.adj[node] {
                if next == prev {
                    continue;
                }
                let room = self.room(edge, next);
                self.shortfall[next] = if room <= limit && room < i128::from(have) {
                    Wait::Link(edge)
                } else {
                    self.shortfall[node]
                };
                stack.push((next, node, room.min(limit)));
            }
        }
        Some(self.shortfall[load])
    }
}
