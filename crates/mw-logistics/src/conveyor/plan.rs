//! 传送带与机械臂的缓存执行计划：预解邻格索引与下游优先顺序，避免每周期重建集合。

use super::{Cells, Ports};
use mw_world::BlockPos;
use std::collections::BTreeSet;

/// 目标是外部存储句柄（非本表内的格子）。
const PORT: u32 = u32::MAX;
/// 目标不可通行（迎面带、机械臂或不可取货的格）。
const BLOCKED: u32 = u32::MAX - 1;

struct Node {
    pos: BlockPos,
    front_pos: BlockPos,
    back_pos: BlockPos,
    front: u32,
    back: u32,
    arm: bool,
    digs: bool,
    moving: bool,
    slots: [Option<u32>; 2],
}

/// 针对给定 `cells` 拓扑与 `moving` 集合预计算的执行计划。
///
/// 拓扑（增删格、改朝向、改种类）或 `moving` 变化时须重新 [`Self::new`]；
/// 仅修改格内货物或采石进度时可直接复用 [`Self::step`]，结果与 [`super::step`] 逐格一致。
pub struct StepPlan {
    nodes: Vec<Node>,
    belts: Vec<u32>,
    arms: Vec<u32>,
    fresh: Vec<u32>,
    stamp: u32,
}

impl StepPlan {
    /// 按当前格子与在转集合构建执行计划。
    pub fn new(cells: &Cells, moving: &BTreeSet<BlockPos>) -> Self {
        let mut nodes = Vec::with_capacity(cells.len());
        for (&pos, cell) in cells {
            nodes.push(Node {
                pos,
                front_pos: cell.front(pos),
                back_pos: cell.back(pos),
                front: PORT,
                back: PORT,
                arm: cell.arm,
                digs: cell.digs,
                moving: moving.contains(&pos),
                slots: cell.slots,
            });
        }
        let n = nodes.len();
        for i in 0..n {
            let from = nodes[i].pos;
            let to = nodes[i].front_pos;
            if let Ok(j) = nodes.binary_search_by_key(&to, |node| node.pos) {
                let target = &nodes[j];
                let head_on = target.front_pos == from;
                nodes[i].front = if target.arm || head_on {
                    BLOCKED
                } else {
                    j as u32
                };
            }
            if nodes[i].arm {
                let back = nodes[i].back_pos;
                if let Ok(j) = nodes.binary_search_by_key(&back, |node| node.pos) {
                    nodes[i].back = if nodes[j].arm { BLOCKED } else { j as u32 };
                }
            }
        }
        let belts = downstream_order(&nodes);
        let arms = (0..n)
            .filter(|&i| nodes[i].moving && nodes[i].arm)
            .map(|i| i as u32)
            .collect();
        Self {
            nodes,
            belts,
            arms,
            fresh: vec![0; n * 2],
            stamp: 0,
        }
    }

    /// 走一个周期，并与 `cells` 同步槽位。若 `cells` 键集合与构建时一致则无堆分配。
    pub fn step(&mut self, cells: &mut Cells, ports: &mut dyn Ports) {
        if self.nodes.len() != cells.len() {
            debug_assert!(false, "StepPlan used after cells topology changed");
            return;
        }
        // 同步外部（如采石机、刷石机）在周期之间直接改写的槽位。
        for (node, (&pos, cell)) in self.nodes.iter_mut().zip(cells.iter()) {
            debug_assert_eq!(node.pos, pos);
            node.slots = cell.slots;
        }
        self.advance(ports);
        for (node, cell) in self.nodes.iter().zip(cells.values_mut()) {
            cell.slots = node.slots;
        }
    }

    fn advance(&mut self, ports: &mut dyn Ports) {
        if self.stamp == u32::MAX {
            self.fresh.fill(0);
            self.stamp = 1;
        } else {
            self.stamp += 1;
        }
        let stamp = self.stamp;
        let nodes = &mut self.nodes;
        let fresh = &mut self.fresh;
        for &idx in &self.belts {
            let i = idx as usize;
            let (pos, front_pos, front, front_slot) = {
                let n = &nodes[i];
                (n.pos, n.front_pos, n.front, n.slots[1])
            };
            if let Some(item) = front_slot.filter(|_| fresh[i * 2 + 1] != stamp) {
                if hand(nodes, ports, pos, front_pos, front, item) {
                    nodes[i].slots[1] = None;
                    if (front as usize) < nodes.len() {
                        fresh[front as usize * 2] = stamp;
                    }
                }
            }
            if nodes[i].slots[1].is_none() && fresh[i * 2] != stamp {
                nodes[i].slots[1] = nodes[i].slots[0].take();
                fresh[i * 2 + 1] = stamp;
            }
        }
        for &idx in &self.arms {
            let i = idx as usize;
            let (pos, front_pos, back_pos, front, back, digs, mut held) = {
                let n = &nodes[i];
                (
                    n.pos,
                    n.front_pos,
                    n.back_pos,
                    n.front,
                    n.back,
                    n.digs,
                    n.slots[0],
                )
            };
            if let Some(item) = held {
                if hand(nodes, ports, pos, front_pos, front, item) {
                    held = None;
                    if (front as usize) < nodes.len() {
                        fresh[front as usize * 2] = stamp;
                    }
                }
            }
            if held.is_none() && !digs {
                held = match back {
                    PORT => ports.take(back_pos, pos),
                    BLOCKED => None,
                    j => {
                        let b = j as usize;
                        let slots = &mut nodes[b].slots;
                        if slots[1].is_some() && fresh[b * 2 + 1] != stamp {
                            slots[1].take()
                        } else if slots[0].is_some() && fresh[b * 2] != stamp {
                            slots[0].take()
                        } else {
                            None
                        }
                    }
                };
            }
            nodes[i].slots[0] = held;
        }
    }
}

fn hand(
    nodes: &mut [Node],
    ports: &mut dyn Ports,
    from: BlockPos,
    to: BlockPos,
    target: u32,
    item: u32,
) -> bool {
    match target {
        PORT => ports.give(to, from, item),
        BLOCKED => false,
        j => {
            let next = &mut nodes[j as usize];
            let free = next.slots[0].is_none();
            if free {
                next.slots[0] = Some(item);
            }
            free
        }
    }
}

/// 在转传送带的下游优先次序，与原 `downstream_first` 完全一致。
fn downstream_order(nodes: &[Node]) -> Vec<u32> {
    let n = nodes.len();
    let mut depth = vec![usize::MAX; n];
    let mut seen = vec![0u32; n];
    let mut path = Vec::new();
    let mut gen = 0u32;
    let mut order = Vec::new();
    for start in 0..n {
        if !nodes[start].moving || nodes[start].arm {
            continue;
        }
        gen += 1;
        path.clear();
        let mut at = start;
        while at < n && depth[at] == usize::MAX && seen[at] != gen {
            seen[at] = gen;
            path.push(at);
            let next = nodes[at].front;
            at = if (next as usize) < n && !nodes[at].arm {
                next as usize
            } else {
                n
            };
        }
        let first = if at < n && depth[at] != usize::MAX {
            depth[at] + 1
        } else {
            0
        };
        for (d, idx) in (first..).zip(path.iter().copied().rev()) {
            depth[idx] = d;
        }
        order.push((depth[start], start as u32));
    }
    order.sort_unstable();
    order.into_iter().map(|(_, i)| i).collect()
}
