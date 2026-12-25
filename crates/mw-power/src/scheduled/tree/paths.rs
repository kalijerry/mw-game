//! 树上残差路径查询、最小次序刷新、瓶颈查找与带符号增量调整。

use super::compact::Branch;
use super::{State, NONE};
use crate::Power;

pub(super) struct Paths<'a> {
    pub(super) branches: &'a [Branch],
    pub(super) state: Vec<State>,
}

impl Paths<'_> {
    // At each reachable ancestor, consider its best descending path.
    // Any down-and-back detour can be dropped on a tree. A saturated
    // upward edge excludes all sources outside the current subtree.
    pub(super) fn first(&self, mut at: usize, lower_bound: u32) -> u32 {
        let mut best = NONE;
        loop {
            let b = &self.branches[at];
            let s = self.state[at];
            best = best.min(s.best);
            if s.flow == b.capacity || best == lower_bound {
                return best;
            }
            at = b.parent as usize;
        }
    }

    pub(super) fn refresh(&mut self, at: usize) -> bool {
        let mut best = self.state[at].local;
        let mut child = at + 1;
        let end = self.branches[at].end as usize;
        while child < end {
            let b = &self.branches[child];
            let s = self.state[child];
            if s.flow > -b.capacity {
                best = best.min(s.best);
            }
            child = b.end as usize;
        }
        std::mem::replace(&mut self.state[at].best, best) != best
    }

    // Find the common ancestor and limiting edge in one pass. At equal
    // limits prefer the first edge from the load, just like Routes::push.
    pub(super) fn limit(
        &self,
        mut load: usize,
        mut source: usize,
        max: Power,
    ) -> (usize, Power, Option<u32>) {
        let mut room = max as i64;
        let mut cut = None;
        while !(load..self.branches[load].end as usize).contains(&source) {
            let b = &self.branches[load];
            let up = b.capacity - self.state[load].flow;
            if up < room {
                room = up;
                cut = Some(b.low_edge);
            }
            load = b.parent as usize;
        }
        let mut down_limit = room;
        while source != load {
            let b = &self.branches[source];
            let down = b.capacity + self.state[source].flow;
            if down < room && down <= down_limit {
                down_limit = down;
                cut = Some(b.high_edge);
            }
            source = b.parent as usize;
        }
        (load, down_limit as Power, cut)
    }

    // Signed delta also handles rollback. Propagate a changed minimum
    // only through open child edges. A reversal can reopen a closed edge.
    pub(super) fn adjust(&mut self, mut at: usize, join: usize, delta: i64, mut dirty: bool) {
        while at != join {
            let b = &self.branches[at];
            let changed = dirty && self.refresh(at);
            let flow = &mut self.state[at].flow;
            let open = *flow > -b.capacity;
            *flow += delta;
            let now = *flow > -b.capacity;
            dirty = open != now || (now && changed);
            at = b.parent as usize;
        }
        while dirty && self.refresh(at) {
            let b = &self.branches[at];
            dirty = self.state[at].flow > -b.capacity;
            at = b.parent as usize;
        }
    }
}
