//! 从 `tree` 拆出：`settle_part`、`measure`、`unchanged` 等。

use super::*;

#[test]
fn internal_exchange_never_enqueues_shared_trunk() {
    use crate::{GridSpec, Link, Port, Source};
    let grid = Grid::new(GridSpec {
        nodes: 8,
        links: [0, 1, 1, 2, 2, 3, 3]
            .into_iter()
            .enumerate()
            .map(|(id, a)| Link {
                a,
                b: id + 1,
                kind: LinkKind::Cable { rated_tier: 0 },
                capacity: 10,
            })
            .collect(),
        sources: vec![Source {
            port: Port {
                node: 0,
                tier: 0,
                width: 1,
                seq: 1,
            },
            kind: SourceKind::Free,
            priority: 1,
            max_output: 10,
        }],
        stores: vec![],
    });
    let mut tree = Tree::build(&grid).unwrap();
    for id in 4..=7 {
        tree.change(id, 1, 10, i64::from(id == 4));
    }
    assert!(tree.settle(&grid, 1));
    assert_eq!(tree.regions(), 2);
    tree.change(4, 0, 10, -1);
    tree.change(5, 0, 10, 1);
    tree.settle_part(&grid, 1, true);
    assert!(tree.trunks.is_empty());
    tree.change(5, 0, 10, -1);
    tree.change(6, 0, 10, 1);
    tree.settle_part(&grid, 1, true);
    assert_eq!(tree.trunks, [1, 0]);
}

impl Tree {
    pub(super) fn settle_part(&mut self, grid: &Grid, q: Power, local: bool) {
        let mut work = std::mem::take(if local {
            &mut self.local
        } else {
            &mut self.trunks
        });
        if work.len() > self.nodes.len() / 4 {
            work.clear();
            work.extend(self.order.iter().rev().copied().filter(|&n| {
                let row = &self.nodes[n];
                row.dirty && row.region.is_some() == local
            }));
        } else {
            work.sort_unstable_by_key(|&n| Reverse(self.nodes[n].depth));
        }
        for i in work.drain(..) {
            let node = &mut self.nodes[i];
            let [requested, granted] = std::mem::take(&mut node.pending);
            node.dirty = false;
            node.demand += requested;
            node.grants += granted;
            let parent = node.parent;
            let limited = node.terminal as u64 > node.min_port / q
                || (parent != i && node.demand as u64 > grid.spec().links[node.edge].capacity / q);
            self.limited -= usize::from(node.limited);
            self.limited += usize::from(limited);
            node.limited = limited;
            if parent == i || (granted == 0 && requested == 0) {
                continue;
            }
            if granted != 0 {
                self.changes.push(i);
                if let Some(r) = node.region {
                    if !self.seen[r] {
                        self.touched.push(r);
                        self.seen[r] = true;
                    }
                }
            }
            self.nodes[parent].pending[0] += requested;
            self.nodes[parent].pending[1] += granted;
            if !self.nodes[parent].dirty {
                debug_assert!(local && self.nodes[parent].region.is_none());
                self.mark(parent);
            }
        }
        if local {
            self.local = work;
        } else {
            self.trunks = work;
        }
    }

    pub fn measure(&mut self, before: &[Power], after: &[Power]) {
        for r in self.touched.drain(..) {
            self.seen[r] = false;
        }
        for node in &self.nodes {
            if let Some(r) = node.region {
                let e = node.edge;
                if !self.seen[r] && before.get(e).copied().unwrap_or(0) != after[e] {
                    self.touched.push(r);
                    self.seen[r] = true;
                }
            }
        }
    }

    pub fn unchanged(&self) -> bool {
        self.changes.is_empty()
    }

    pub fn write(&self, usage: &mut [Power], q: Power, reset: bool) {
        let nodes = if reset {
            &self.order[1..]
        } else {
            &self.changes
        };
        for &index in nodes {
            let node = &self.nodes[index];
            usage[node.edge] = node.grants as u64 * q;
        }
    }
}
