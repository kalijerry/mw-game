//! 管网的图：分网、找回冷源的最短路、沿路占流量。

use crate::{Cell, Net, Pipe};
use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, VecDeque};

pub(crate) struct Node {
    pub(crate) pipe: Pipe,
    pub(crate) net: usize,
    /// 朝最近冷源的下一格；冷源出口和没有冷源的网为 `None`。
    pub(crate) up: Option<Cell>,
    pub(crate) dist: u64,
    pub(crate) left: u64,
}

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

/// 贴着 `at`（含 `at` 自身）的管子格。
pub(crate) fn touching(nodes: &BTreeMap<Cell, Node>, at: Cell) -> impl Iterator<Item = Cell> + '_ {
    std::iter::once(at)
        .chain(around(at))
        .filter(|cell| nodes.contains_key(cell))
}

pub(crate) fn label(pipes: &BTreeMap<Cell, Pipe>) -> (BTreeMap<Cell, Node>, Vec<Net>) {
    let mut nodes: BTreeMap<Cell, Node> = BTreeMap::new();
    let mut nets = Vec::new();
    for (&first, &pipe) in pipes {
        if nodes.contains_key(&first) {
            continue;
        }
        let net = nets.len();
        nets.push(Net {
            first,
            grade: None,
            capacity: 0,
            leak: 0,
            demand: 0,
            granted: 0,
        });
        let node = |pipe: Pipe| Node {
            pipe,
            net,
            up: None,
            dist: u64::MAX,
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
    }
    (nodes, nets)
}

/// 从全部冷源出口同时向外走，记下每格回冷源的最短路。
pub(crate) fn route(nodes: &mut BTreeMap<Cell, Node>, mouths: &[Cell]) {
    let mut queue = VecDeque::new();
    for &mouth in mouths {
        if let Some(node) = nodes.get_mut(&mouth) {
            if node.dist != 0 {
                node.dist = 0;
                queue.push_back(mouth);
            }
        }
    }
    while let Some(at) = queue.pop_front() {
        let dist = nodes[&at].dist + 1;
        for next in around(at) {
            if let Some(node) = nodes.get_mut(&next) {
                if node.dist == u64::MAX {
                    node.dist = dist;
                    node.up = Some(at);
                    queue.push_back(next);
                }
            }
        }
    }
}

/// 沿回冷源的路占用流量，返回实际占到多少。
pub(crate) fn draw(nodes: &mut BTreeMap<Cell, Node>, from: Cell, want: u64) -> u64 {
    let mut got = want;
    let mut at = Some(from);
    while let Some(cell) = at {
        got = got.min(nodes[&cell].left);
        at = nodes[&cell].up;
    }
    let mut at = Some(from);
    while let Some(cell) = at {
        if let Some(node) = nodes.get_mut(&cell) {
            node.left -= got;
            at = node.up;
        }
    }
    got
}
