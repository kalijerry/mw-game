//! Shortest paths from one node, shared by every target asked for in a row.

/// A breadth-first search from one node that stops at its target and can go on to
/// further ones. The order of discovery does not depend on the target, so the paths
/// are those a fresh search would find, as long as the same links can be crossed.
#[derive(Default)]
pub(super) struct Search {
    from: Option<usize>,
    head: usize,
    seen: Vec<bool>,
    parent: Vec<(usize, usize)>,
    queue: Vec<usize>,
}

impl Search {
    /// Whether `to` can be reached from `from`, and the nodes visited to find out.
    pub(super) fn reach(
        &mut self,
        adj: &[Vec<(usize, usize)>],
        from: usize,
        to: usize,
        crosses: impl Fn(usize, usize) -> bool,
    ) -> (bool, u64) {
        // Trees never search, so the buffers wait for the first question.
        if self.seen.is_empty() {
            self.seen = vec![false; adj.len()];
            self.parent = vec![(0, 0); adj.len()];
        }
        if self.from != Some(from) {
            // Clear only vertices visited last time.
            for n in self.queue.drain(..) {
                self.seen[n] = false;
            }
            self.from = Some(from);
            self.head = 0;
            self.queue.push(from);
            self.seen[from] = true;
        }
        let start = self.head;
        while !self.seen[to] && self.head < self.queue.len() {
            let n = self.queue[self.head];
            self.head += 1;
            for &(edge, other) in &adj[n] {
                if self.seen[other] || !crosses(edge, n) {
                    continue;
                }
                self.seen[other] = true;
                self.parent[other] = (n, edge);
                self.queue.push(other);
            }
        }
        (self.seen[to], (self.head - start) as u64)
    }

    /// Forgets the running search: the links it could cross have changed.
    pub(super) fn restart(&mut self) {
        self.from = None;
    }

    /// The node and link that `at`, reached before, was first entered from.
    pub(super) fn step(&self, at: usize) -> (usize, usize) {
        self.parent[at]
    }
}
