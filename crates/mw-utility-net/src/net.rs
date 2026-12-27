//! 管网的图：分网、朝供方的最短路、沿路占流量。

use crate::{Cell, Pipe};
use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, VecDeque};

pub(crate) struct Node {
    pub(crate) pipe: Pipe,
    pub(crate) net: usize,
    /// 朝最近供方的下一格。
    up: Option<Cell>,
    seen: bool,
    left: u64,
}

pub(crate) type Nodes = BTreeMap<Cell, Node>;

fn around(at: Cell) -> impl Iterator<Item = Cell> {
    const SIDES: [[i8; 3]; 6] = [
        [-1, 0, 0],
        [1, 0, 0],
        [0, -1, 0],
        [0, 1, 0],
        [0, 0, -1],
        [0, 0, 1],
    ];
    SIDES.into_iter().filter_map(move |side| {
        Some([
            at[0].checked_add(side[0].into())?,
            at[1].checked_add(side[1].into())?,
            at[2].checked_add(side[2].into())?,
        ])
    })
}

/// 贴着 `at`（含自身）的管子格。
pub(crate) fn touching(nodes: &Nodes, at: Cell) -> impl Iterator<Item = Cell> + '_ {
    std::iter::once(at)
        .chain(around(at))
        .filter(|cell| nodes.contains_key(cell))
}

/// 分网，返回格子表和网的个数。
pub(crate) fn label(pipes: &BTreeMap<Cell, Pipe>) -> (Nodes, usize) {
    let mut nodes = Nodes::new();
    let mut nets = 0;
    for (&first, &pipe) in pipes {
        if nodes.contains_key(&first) {
            continue;
        }
        let node = |pipe: Pipe| Node {
            pipe,
            net: nets,
            up: None,
            seen: false,
            left: pipe.flow(),
        };
        nodes.insert(first, node(pipe));
        let mut queue = vec![first];
        while let Some(at) = queue.pop() {
            for next in around(at) {
                if let Some(&pipe) = pipes.get(&next) {
                    if let Entry::Vacant(free) = nodes.entry(next) {
                        free.insert(node(pipe));
                        queue.push(next);
                    }
                }
            }
        }
        nets += 1;
    }
    (nodes, nets)
}

/// 从全部供方出口同时向外走，记下每格回供方的最短路。
pub(crate) fn route(nodes: &mut Nodes, roots: impl IntoIterator<Item = Cell>) {
    let mut queue = VecDeque::new();
    for root in roots {
        if let Some(node) = nodes.get_mut(&root) {
            if !std::mem::replace(&mut node.seen, true) {
                queue.push_back(root);
            }
        }
    }
    while let Some(at) = queue.pop_front() {
        for next in around(at) {
            if let Some(node) = nodes.get_mut(&next) {
                if !node.seen {
                    node.seen = true;
                    node.up = Some(at);
                    queue.push_back(next);
                }
            }
        }
    }
}

/// 从 `from` 沿路送 `want`，返回实际能过的量并占掉余量。
pub(crate) fn send(nodes: &mut Nodes, from: Cell, want: u64) -> u64 {
    let mut fits = want;
    let mut at = Some(from);
    while let Some(node) = at.and_then(|cell| nodes.get(&cell)) {
        fits = fits.min(node.left);
        at = node.up;
    }
    let mut at = Some(from);
    while let Some(node) = at.and_then(|cell| nodes.get_mut(&cell)) {
        node.left -= fits;
        at = node.up;
    }
    fits
}
