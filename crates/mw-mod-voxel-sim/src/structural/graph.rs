//! 先按六邻接广搜，再从地面向外按承载余量降序传播，最后提取余量为零的连通分量。
//! 散列表只查下标，所有遍历次序由队列与固定面序确定。稠密邻接表供后两遍复用。
use super::{Detachment, Strength, StructuralRules, MAX_STRENGTH};
use crate::cells::arr;
use crate::fall_cluster::ClusterBounds;
use crate::{PhysicsRead, MAX_CLUSTER_CELLS};
use mw_world::{BlockId, BlockPos, Face};
use std::collections::{BTreeSet, HashMap};

const NONE: u16 = u16::MAX;
const _: () = assert!(MAX_CLUSTER_CELLS < NONE as usize);

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Node {
    pub pos: BlockPos,
    pub id: BlockId,
    pub level: u8,
    adjacent: [u16; 6],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Scan {
    pub nodes: Vec<Node>,
    pub cursor: usize,
    index: HashMap<BlockPos, u16>,
    pub bounds: ClusterBounds,
    pub clipped: bool,
}

impl Scan {
    pub fn start(p: BlockPos, id: BlockId) -> Self {
        let mut s = Self {
            nodes: Vec::new(),
            cursor: 0,
            index: HashMap::new(),
            bounds: ClusterBounds::single(arr(p)),
            clipped: false,
        };
        s.insert(p, id);
        s
    }

    pub fn seed(&self) -> BlockPos {
        self.nodes[0].pos
    }

    pub fn complete(&self) -> bool {
        self.cursor == self.nodes.len()
    }

    pub fn touches(&self, p: BlockPos) -> bool {
        self.index.contains_key(&p)
            || Face::ALL
                .into_iter()
                .any(|f| self.index.contains_key(&p.neighbor(f)))
    }

    pub fn insert(&mut self, pos: BlockPos, id: BlockId) -> Option<u16> {
        if self.nodes.len() >= MAX_CLUSTER_CELLS || !self.bounds.try_extend(arr(pos)) {
            return None;
        }
        let i = self.nodes.len() as u16;
        if self.index.insert(pos, i).is_some() {
            return None;
        }
        self.nodes.push(Node {
            pos,
            id,
            level: 0,
            adjacent: [NONE; 6],
        });
        Some(i)
    }

    /// 编码只保留队列，邻接表从已展开的前缀重建。
    pub fn restore_edges(&mut self) -> bool {
        let mut reached = vec![false; self.nodes.len()];
        reached[0] = true;
        for (i, node) in self.nodes[..self.cursor].iter_mut().enumerate() {
            if !reached[i] {
                return false;
            }
            for face in Face::ALL {
                if let Some(&j) = self.index.get(&node.pos.neighbor(face)) {
                    node.adjacent[face as usize] = j;
                    reached[j as usize] = true;
                }
            }
        }
        reached.into_iter().all(|v| v)
    }

    pub fn expand(
        &mut self,
        view: &dyn PhysicsRead,
        rules: &StructuralRules,
        budget: &mut usize,
    ) -> Result<(), BlockPos> {
        while !self.complete() && *budget > 0 {
            *budget -= 1;
            let i = self.cursor;
            let p = self.nodes[i].pos;
            for face in Face::ALL {
                let q = p.neighbor(face);
                let j = if let Some(&other) = self.index.get(&q) {
                    other
                } else {
                    if !super::safe(q) {
                        self.nodes[i].level = MAX_STRENGTH;
                        self.clipped = true;
                        continue;
                    }
                    let id = view.block(arr(q)).ok_or(q)?;
                    if !rules.member(view, id) {
                        if face == Face::NegY
                            && view
                                .registry()
                                .def(id)
                                .is_some_and(|d| d.solid && !d.falling)
                        {
                            let n = &mut self.nodes[i];
                            n.level = n
                                .level
                                .max(rules.materials[&n.id].bearing.clamp(1, MAX_STRENGTH));
                        }
                        continue;
                    }
                    let Some(other) = self.insert(q, id) else {
                        // 截面外可能有锚，绝不能把没查到的格子当空气。剥离后从新缺口继续。
                        self.nodes[i].level = MAX_STRENGTH;
                        self.clipped = true;
                        continue;
                    };
                    other
                };
                self.nodes[i].adjacent[face as usize] = j;
            }
            self.cursor += 1;
        }
        Ok(())
    }

    fn propagate(&mut self, rules: &StructuralRules) {
        let mut layers: [Vec<usize>; MAX_STRENGTH as usize + 1] = Default::default();
        let mut strength = Vec::with_capacity(self.nodes.len());
        for (i, node) in self.nodes.iter().enumerate() {
            strength.push(rules.materials[&node.id]);
            if node.level > 1 {
                layers[node.level as usize].push(i);
            }
        }
        // 每条边最多传一次。较弱的路径即使先入桶，也不会重复展开。
        for level in (2..=MAX_STRENGTH).rev() {
            while let Some(i) = layers[level as usize].pop() {
                if self.nodes[i].level != level {
                    continue;
                }
                for (face, j) in self.nodes[i].adjacent.into_iter().enumerate() {
                    let j = j as usize;
                    if j == NONE as usize {
                        continue;
                    }
                    let limit = |m: Strength| {
                        if face == Face::PosY as usize {
                            m.bearing
                        } else {
                            m.shear
                        }
                    };
                    let pass = (level - 1).min(limit(strength[i])).min(limit(strength[j]));
                    if pass > self.nodes[j].level {
                        self.nodes[j].level = pass;
                        if pass > 1 {
                            layers[pass as usize].push(j);
                        }
                    }
                }
            }
        }
    }

    pub fn extract(
        mut self,
        rules: &StructuralRules,
        pending: &mut BTreeSet<BlockPos>,
        out: &mut Vec<Detachment>,
        slots: usize,
    ) {
        // 最常见的完整悬空簇已经连通，不必再传播、分簇或分配第二条队列。
        if self.nodes.iter().all(|n| n.level == 0) {
            let cells: Vec<_> = self
                .nodes
                .into_iter()
                .map(|n| {
                    pending.remove(&n.pos);
                    (n.pos, n.id)
                })
                .collect();
            let pivot = rules.rigid_toppling.then(|| column(&cells)).flatten();
            if rules.structural_collapse || pivot.is_some() {
                out.push(Detachment { cells, pivot });
            }
            return;
        }
        if self.nodes.iter().any(|n| n.level > 1) {
            self.propagate(rules);
        }
        pending.remove(&self.seed());
        let mut queue = Vec::new();
        for start in 0..self.nodes.len() {
            let p = self.nodes[start].pos;
            if !self.clipped {
                pending.remove(&p);
            }
            if self.nodes[start].level != 0 {
                continue;
            }
            queue.clear();
            queue.push(start);
            self.nodes[start].level = 1;
            let mut cells = Vec::new();
            let mut head = 0;
            while head < queue.len() {
                let n = &self.nodes[queue[head]];
                head += 1;
                cells.push((n.pos, n.id));
                if self.clipped {
                    pending.remove(&n.pos);
                }
                for j in n.adjacent {
                    if j != NONE && self.nodes[j as usize].level == 0 {
                        self.nodes[j as usize].level = 1;
                        queue.push(j as usize);
                    }
                }
            }
            let pivot = rules
                .rigid_toppling
                .then(|| column(&cells))
                .flatten()
                .filter(|base| !self.index.contains_key(base));
            if !rules.structural_collapse && pivot.is_none() {
                continue;
            }
            if out.len() < slots {
                out.push(Detachment { cells, pivot });
            } else {
                pending.insert(p);
            }
        }
    }
}

/// 竖向跨度超过水平跨度且存在连续主干，选择坐标最小的完整柱底。
fn column(cells: &[(BlockPos, BlockId)]) -> Option<BlockPos> {
    let mut lo = arr(cells[0].0);
    let mut hi = lo;
    for &(p, _) in cells {
        let v = arr(p);
        lo = [0, 1, 2].map(|i| lo[i].min(v[i]));
        hi = [0, 1, 2].map(|i| hi[i].max(v[i]));
    }
    let height = hi[1] - lo[1];
    if height <= (hi[0] - lo[0]).max(hi[2] - lo[2]) {
        return None;
    }
    let mut columns = HashMap::new();
    for &(p, _) in cells {
        *columns.entry((p.x, p.z)).or_insert(0usize) += 1;
    }
    cells
        .iter()
        .map(|&(p, _)| p)
        .filter(|p| p.y == lo[1] && columns[&(p.x, p.z)] == height as usize + 1)
        .min()
        .map(|p| p.neighbor(Face::NegY))
}
