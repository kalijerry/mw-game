//! Component-scoped power path routing with resumable residual BFS and cut pruning.

use crate::component::ComponentGraph;
use crate::{GridSpec, Power};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Method {
    /// One shortest path per supply. Existing reservations stay fixed.
    Greedy,
    /// Shortest augmenting paths, including reversals of earlier paths.
    Flow,
    /// Try parallel paths, but never reverse a load to charge a store.
    Charging,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum PushMiss {
    None,
    Edge(usize),
    Deferred,
}

pub(crate) struct Routes<'a> {
    spec: &'a GridSpec,
    comp: &'a ComponentGraph,
    c: usize,
    link_base: usize,
    method: Method,
    // Signed in search direction (a -> b is positive). i128 avoids overflow at u64::MAX.
    flow: Vec<i128>,
    flow_epoch: u64,
    load_epoch: u64,
    changed: Vec<bool>,
    undo: Vec<(usize, i128)>,
    seen_gen: Vec<u32>,
    cur_gen: u32,
    // (prev_local, local_edge, dir)
    parent: Vec<(usize, usize, i8)>,
    queue: Vec<usize>,
    bfs_from: usize,
    bfs_epoch: u64,
    bfs_respect: bool,
    bfs_gen: u32,
    bfs_head: usize,
    // Transitive cut intersection for Flow mode: node is alive iff in all cuts of load_epoch.
    alive_epoch: Vec<u64>,
    alive_count: Vec<u32>,
    cut_count: u32,
}

impl<'a> Routes<'a> {
    pub(crate) fn new(
        spec: &'a GridSpec,
        comp: &'a ComponentGraph,
        c: usize,
        method: Method,
    ) -> Self {
        let n = comp.comp_node_count[c];
        let (link_base, m) = comp.comp_links[c];
        Self {
            spec,
            comp,
            c,
            link_base,
            method,
            flow: vec![0; m],
            flow_epoch: 1,
            load_epoch: 1,
            changed: vec![false; m],
            undo: Vec::new(),
            seen_gen: vec![0; n],
            cur_gen: 0,
            parent: vec![(0, 0, 1); n],
            queue: Vec::new(),
            bfs_from: usize::MAX,
            bfs_epoch: 0,
            bfs_respect: true,
            bfs_gen: 0,
            bfs_head: 0,
            alive_epoch: vec![0; n],
            alive_count: vec![0; n],
            cut_count: 0,
        }
    }

    pub(crate) fn begin_load(&mut self) {
        self.load_epoch = self.load_epoch.wrapping_add(1).max(1);
        self.cut_count = 0;
    }

    pub(crate) fn finish_batch(&mut self, accepted: bool) {
        let rolled_back = !accepted && !self.undo.is_empty();
        for (edge, old) in self.undo.drain(..) {
            self.changed[edge] = false;
            if !accepted {
                self.flow[edge] = old;
            }
        }
        if rolled_back {
            self.flow_epoch = self.flow_epoch.wrapping_add(1).max(1);
            self.bfs_gen = 0;
        }
    }

    pub(crate) fn begin_charging(&mut self) {
        if self.method == Method::Flow {
            self.method = Method::Charging;
            self.bfs_gen = 0;
            self.cut_count = 0;
        }
    }

    pub(crate) fn write_usage(&self, out: &mut [Power]) {
        for (i, &f) in self.flow.iter().enumerate() {
            out[i] = f.unsigned_abs() as Power;
        }
    }

    fn cap(&self, edge: usize) -> i128 {
        i128::from(self.spec.links[self.comp.links_flat[self.link_base + edge]].capacity)
    }

    fn room_dir(&self, edge: usize, dir: i128) -> i128 {
        let taken = if self.method == Method::Flow {
            self.flow[edge] * dir
        } else {
            self.flow[edge].abs()
        };
        self.cap(edge) - taken
    }

    fn is_dead(&self, to: usize) -> bool {
        self.method == Method::Flow
            && self.cut_count > 0
            && !(self.alive_epoch[to] == self.load_epoch && self.alive_count[to] == self.cut_count)
    }

    fn record_cut(&mut self) {
        let prev = self.cut_count;
        let next = prev + 1;
        if prev == 0 {
            for &u in &self.queue {
                self.alive_epoch[u] = self.load_epoch;
                self.alive_count[u] = 1;
            }
        } else {
            for &u in &self.queue {
                if self.alive_epoch[u] == self.load_epoch && self.alive_count[u] == prev {
                    self.alive_count[u] = next;
                }
            }
        }
        self.cut_count = next;
    }

    fn search(&mut self, from: usize, to: usize, respect_capacity: bool) -> bool {
        if respect_capacity && self.is_dead(to) {
            return false;
        }
        let resumable = self.bfs_gen != 0
            && self.bfs_from == from
            && self.bfs_epoch == self.flow_epoch
            && self.bfs_respect == respect_capacity;
        if !resumable {
            if self.cur_gen == u32::MAX {
                self.seen_gen.fill(0);
                self.cur_gen = 1;
            } else {
                self.cur_gen += 1;
            }
            self.queue.clear();
            self.queue.push(from);
            self.seen_gen[from] = self.cur_gen;
            self.bfs_from = from;
            self.bfs_epoch = self.flow_epoch;
            self.bfs_respect = respect_capacity;
            self.bfs_gen = self.cur_gen;
            self.bfs_head = 0;
        }
        if self.seen_gen[to] == self.bfs_gen {
            return true;
        }
        let did_work = self.bfs_head < self.queue.len();
        while self.bfs_head < self.queue.len() {
            let n = self.queue[self.bfs_head];
            self.bfs_head += 1;
            for k in self.comp.neighbors(self.c, n) {
                let other = self.comp.csr_to[k];
                let edge = self.comp.csr_edge[k];
                let dir = self.comp.csr_dir[k];
                if self.seen_gen[other] == self.bfs_gen
                    || (respect_capacity && self.room_dir(edge, i128::from(dir)) == 0)
                {
                    continue;
                }
                self.seen_gen[other] = self.bfs_gen;
                self.parent[other] = (n, edge, dir);
                self.queue.push(other);
            }
            if self.seen_gen[to] == self.bfs_gen {
                return true;
            }
        }
        if did_work && respect_capacity && self.method == Method::Flow {
            self.record_cut();
        }
        false
    }

    /// Called lazily at most once after a batch fails to explain the bottleneck.
    pub(crate) fn blocked(&mut self, from: usize, to: usize) -> Option<usize> {
        if !self.search(from, to, false) {
            return None;
        }
        let mut limit = None;
        let mut at = to;
        while at != from {
            let (prev, edge, dir) = self.parent[at];
            if self.room_dir(edge, i128::from(dir)) == 0 {
                limit = Some(self.comp.links_flat[self.link_base + edge]);
            }
            at = prev;
        }
        limit
    }

    /// Take up to `cap`. Every augmentation preserves net draw/delivery at intermediate nodes.
    pub(crate) fn push(&mut self, from: usize, to: usize, cap: Power) -> (Power, PushMiss) {
        if from == to {
            return (cap, PushMiss::None);
        }
        let mut moved = 0;
        while moved < cap {
            if !self.search(from, to, true) {
                return (moved, PushMiss::Deferred);
            }
            let mut amount = i128::from(cap - moved);
            let mut limit = None;
            let mut at = to;
            while at != from {
                let (prev, edge, dir) = self.parent[at];
                let room = self.room_dir(edge, i128::from(dir));
                if room <= amount {
                    amount = room;
                    limit = Some(edge);
                }
                at = prev;
            }
            at = to;
            while at != from {
                let (prev, edge, dir) = self.parent[at];
                let old = self.flow[edge];
                if !self.changed[edge] {
                    self.changed[edge] = true;
                    self.undo.push((edge, old));
                }
                self.flow[edge] = if self.method == Method::Flow {
                    old + amount * i128::from(dir)
                } else {
                    old.abs() + amount
                };
                at = prev;
            }
            self.flow_epoch = self.flow_epoch.wrapping_add(1).max(1);
            self.bfs_gen = 0;
            moved += amount as Power;
            if self.method == Method::Greedy && moved < cap {
                let edge = limit.map(|e| self.comp.links_flat[self.link_base + e]);
                return (moved, edge.map_or(PushMiss::Deferred, PushMiss::Edge));
            }
        }
        (moved, PushMiss::None)
    }
}
