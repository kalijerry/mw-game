use super::{Cell, Freight, Ledger, Location, COUNT, PACKET, SINK_CAPACITY};
use crate::CLOCK_LIMIT;

impl Freight {
    /// The caller supplies installed pipe cells in source-to-sink order,
    /// excluding the two containers. A disconnected or invalid route freezes
    /// all packets. Other installed cells always keep their own cargo.
    pub fn advance(&mut self, ms: u32, route: &[Cell]) {
        let state = &mut self.0;
        let delta = (CLOCK_LIMIT - state.now_ms).min(u64::from(ms));
        state.now_ms += delta;

        if route.is_empty() || route.len() > COUNT {
            return;
        }
        let mut path = [0; COUNT];
        for (i, &cell) in route.iter().enumerate() {
            if i > 0 && !adjacent(route[i - 1], cell) {
                return;
            }
            let Some(id) = state
                .parts
                .iter()
                .position(|p| p.location == Location::Installed(cell))
            else {
                return;
            };
            if path[..i].contains(&id) {
                return;
            }
            path[i] = id;
        }
        let path = &path[..route.len()];
        let mut remaining = delta as u32;
        state.settle(path);
        while remaining > 0 {
            // Only positive remaining service times generate events. A full
            // sink and a blocked line can be skipped in one jump.
            let Some(next) = path
                .iter()
                .filter_map(|&i| {
                    let p = &state.parts[i];
                    let wait = p.kind.duration_ms() - p.elapsed_ms;
                    (p.cargo > 0 && wait != 0).then_some(wait)
                })
                .min()
            else {
                break;
            };
            let step = next.min(remaining);
            for &i in path {
                let pipe = &mut state.parts[i];
                if pipe.cargo != 0 && pipe.elapsed_ms < pipe.kind.duration_ms() {
                    pipe.elapsed_ms += step;
                }
            }
            remaining -= step;
            state.settle(path);
        }
    }
}

fn adjacent(a: Cell, b: Cell) -> bool {
    a.into_iter()
        .zip(b)
        .map(|(x, y)| u64::from(x.abs_diff(y)))
        .sum::<u64>()
        == 1
}

impl Ledger {
    fn settle(&mut self, path: &[usize]) {
        // Reverse traversal allows a freshly vacated cell to accept one
        // packet at this instant, without ever moving a new arrival twice.
        for (index, &id) in path.iter().enumerate().rev() {
            let pipe = &self.parts[id];
            if pipe.elapsed_ms < pipe.kind.duration_ms() {
                continue;
            }
            let cargo = pipe.cargo;
            if let Some(&next) = path.get(index + 1) {
                if self.parts[next].cargo != 0 {
                    continue;
                }
                self.parts[next].cargo = cargo;
                self.parts[id].cargo = 0;
            } else {
                let accepted = cargo.min(SINK_CAPACITY - self.sink);
                self.sink += accepted;
                self.parts[id].cargo -= accepted;
            }
            if self.parts[id].cargo == 0 {
                self.parts[id].elapsed_ms = 0;
            }
        }
        let inlet = &mut self.parts[path[0]];
        if inlet.cargo == 0 {
            inlet.cargo = self.source.min(PACKET);
            self.source -= inlet.cargo;
        }
    }
}

impl Freight {
    /// Return a shortest connected path including both endpoints. Only the
    /// installed inventory participates. The same coordinate order resolves
    /// ties after rebuilding a layout, independent of casing identities.
    pub fn route(&self, source: Cell, sink: Cell) -> Vec<Cell> {
        use std::collections::{BTreeMap, BTreeSet, VecDeque};

        let mut unseen: BTreeSet<_> = self.pipes().map(|p| p.0).collect();
        if source == sink || unseen.contains(&source) || unseen.contains(&sink) {
            return Vec::new();
        }
        let mut queue = VecDeque::from([source]);
        let mut parent = BTreeMap::new();
        while let Some(cell) = queue.pop_front() {
            if cell != source && adjacent(cell, sink) {
                let mut path = vec![sink, cell];
                let mut p = cell;
                while let Some(&prev) = parent.get(&p) {
                    path.push(prev);
                    p = prev;
                }
                path.reverse();
                return path;
            }
            unseen.retain(|&next| {
                if adjacent(cell, next) {
                    queue.push_back(next);
                    parent.insert(next, cell);
                    false
                } else {
                    true
                }
            });
        }
        Vec::new()
    }
}
