//! 抽象地牢图文法类型与拓扑不变量查询。
//!
//! 定义 8 类 [`NodeKind`]、5 类 [`EdgeKind`]、3 档 [`DungeonSize`] 与 [`AbstractGraph`]；
//! 实际重写规则位于 [`crate::graph_expand`] 并经本模块重导出。

pub use crate::graph_expand::{expand_grammar, simplified_fallback};
use mw_worldgen::hash::hash3_versioned;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// 端口图节点数硬上限（与 `socket::MAX_NODES` 保持一致）。
pub const GRAPH_MAX_NODES: usize = 48;

/// 抽象图文法节点类型（8 种语义角色）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NodeKind {
    /// 入口门厅。
    Entrance,
    /// 跨层竖井/楼梯井。
    Shaft,
    /// 大跨度中庭大厅。
    Hall,
    /// 连接走廊。
    Corridor,
    /// 机关/水体/低光挑战室。
    Challenge,
    /// 侧翼密室。
    BranchVault,
    /// 单向/隐藏捷径门。
    ShortcutGate,
    /// 核心终厅。
    CoreChamber,
}

/// 抽象图文法边类型。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EdgeKind {
    /// 主线必达通路。
    Main,
    /// 侧翼支线。
    Branch,
    /// 回环连边。
    Loop,
    /// 捷径门连边。
    Shortcut,
    /// 主垂直通道连边。
    Vertical,
}

/// 地牢规模档位。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DungeonSize {
    /// 小型地牢。
    Small,
    /// 中型地牢（保证 `loops >= 1`）。
    Medium,
    /// 大型地牢（保证 `loops >= 1` 与更多支线/回环）。
    Large,
}

/// 抽象图节点。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GraphNode {
    /// 节点唯一标识（与数组下标一致）。
    pub id: u16,
    /// 节点语义类型。
    pub kind: NodeKind,
    /// 所在地下层级（0 为入口层，递增向深处延伸）。
    pub level: u8,
    /// 距入口的逻辑主线深度。
    pub depth: u16,
    /// 节点确定性微变体种子标记。
    pub seed_tag: u64,
}

/// 抽象图无向逻辑边（保留重写方向 `from -> to`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GraphEdge {
    /// 起点节点标识。
    pub from: u16,
    /// 终点节点标识。
    pub to: u16,
    /// 边语义类别。
    pub kind: EdgeKind,
}

/// 展开后的地牢抽象任务图。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AbstractGraph {
    /// 节点表（下标即 `GraphNode::id`）。
    pub nodes: Vec<GraphNode>,
    /// 边表。
    pub edges: Vec<GraphEdge>,
    /// 实际层数（夹紧于 `1..=4`）。
    pub levels: u8,
}

impl AbstractGraph {
    /// 返回入口节点标识。
    pub fn entrance(&self) -> u16 {
        self.nodes
            .iter()
            .find(|n| n.kind == NodeKind::Entrance)
            .map(|n| n.id)
            .unwrap_or(0)
    }

    /// 返回核心终厅节点标识。
    pub fn core(&self) -> u16 {
        self.nodes
            .iter()
            .find(|n| n.kind == NodeKind::CoreChamber)
            .map(|n| n.id)
            .unwrap_or(self.nodes.len().saturating_sub(1) as u16)
    }

    /// 计算无向图的环路秩（圈数 `E - V + C`）。
    pub fn loop_count(&self) -> usize {
        let v = self.nodes.len();
        if v == 0 {
            return 0;
        }
        let mut adj: Vec<Vec<usize>> = vec![Vec::new(); v];
        let mut seen_pairs = BTreeSet::new();
        let mut unique_edges = 0usize;
        for e in &self.edges {
            let (a, b) = (e.from as usize, e.to as usize);
            if a == b || a >= v || b >= v {
                continue;
            }
            let pair = if a < b { (a, b) } else { (b, a) };
            if seen_pairs.insert(pair) {
                adj[a].push(b);
                adj[b].push(a);
                unique_edges += 1;
            }
        }
        let mut visited = vec![false; v];
        let mut components = 0usize;
        for start in 0..v {
            if visited[start] {
                continue;
            }
            components += 1;
            let mut q = VecDeque::new();
            visited[start] = true;
            q.push_back(start);
            while let Some(u) = q.pop_front() {
                for &nx in &adj[u] {
                    if !visited[nx] {
                        visited[nx] = true;
                        q.push_back(nx);
                    }
                }
            }
        }
        (unique_edges + components).saturating_sub(v)
    }

    /// 判断仅沿着 `Main` 与 `Vertical` 边是否可从入口到达核心终厅。
    pub fn main_path_reachable(&self) -> bool {
        let start = self.entrance();
        let goal = self.core();
        let mut adj: BTreeMap<u16, Vec<u16>> = BTreeMap::new();
        for e in &self.edges {
            if matches!(e.kind, EdgeKind::Main | EdgeKind::Vertical) {
                adj.entry(e.from).or_default().push(e.to);
                adj.entry(e.to).or_default().push(e.from);
            }
        }
        let mut visited = BTreeSet::new();
        let mut q = VecDeque::new();
        visited.insert(start);
        q.push_back(start);
        while let Some(u) = q.pop_front() {
            if u == goal {
                return true;
            }
            if let Some(list) = adj.get(&u) {
                for &nx in list {
                    if visited.insert(nx) {
                        q.push_back(nx);
                    }
                }
            }
        }
        false
    }

    /// 统计每一相邻层 `(l, l + 1)` 之间的 `(主垂直通道数, 侧翼竖井/捷径数)`。
    pub fn vertical_counts_by_level(&self) -> Vec<(usize, usize)> {
        if self.levels <= 1 {
            return Vec::new();
        }
        let mut out = vec![(0usize, 0usize); usize::from(self.levels - 1)];
        for e in &self.edges {
            let na = &self.nodes[e.from as usize];
            let nb = &self.nodes[e.to as usize];
            if na.level == nb.level {
                continue;
            }
            let lo = usize::from(na.level.min(nb.level));
            if lo >= out.len() {
                continue;
            }
            match e.kind {
                EdgeKind::Vertical => out[lo].0 += 1,
                EdgeKind::Shortcut | EdgeKind::Loop => out[lo].1 += 1,
                _ => {}
            }
        }
        out
    }

    pub(crate) fn push_node(
        &mut self,
        seed: i64,
        site_id: u64,
        kind: NodeKind,
        level: u8,
    ) -> Option<u16> {
        if self.nodes.len() >= GRAPH_MAX_NODES {
            return None;
        }
        let id = self.nodes.len() as u16;
        let seed_tag = hash3_versioned(
            1,
            seed,
            0x5047_0001,
            site_id as i64,
            i64::from(id),
            i64::from(level),
        );
        self.nodes.push(GraphNode {
            id,
            kind,
            level,
            depth: 0,
            seed_tag,
        });
        Some(id)
    }

    pub(crate) fn push_edge(&mut self, from: u16, to: u16, kind: EdgeKind) {
        if from != to {
            self.edges.push(GraphEdge { from, to, kind });
        }
    }

    pub(crate) fn assign_depths(&mut self) {
        let start = self.entrance();
        let mut adj: Vec<Vec<u16>> = vec![Vec::new(); self.nodes.len()];
        for e in &self.edges {
            adj[e.from as usize].push(e.to);
            adj[e.to as usize].push(e.from);
        }
        let mut seen = vec![false; self.nodes.len()];
        let mut q = VecDeque::new();
        seen[start as usize] = true;
        self.nodes[start as usize].depth = 0;
        q.push_back(start);
        while let Some(u) = q.pop_front() {
            let d = self.nodes[u as usize].depth;
            for &nx in &adj[u as usize] {
                if !seen[nx as usize] {
                    seen[nx as usize] = true;
                    self.nodes[nx as usize].depth = d + 1;
                    q.push_back(nx);
                }
            }
        }
    }
}
