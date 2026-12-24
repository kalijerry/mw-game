//! 将末级分叉以下的子树作为一个区域，向上游只提交边界流量差。
//! 电缆只能有唯一上游。无递归，长距离干线不会耗尽线程栈。
use crate::{Grid, LinkKind, Power, SourceKind, TermStatus};
use std::cmp::Reverse;
mod settle_part;

#[derive(Default)]
struct Node {
    parent: usize,
    edge: usize,
    depth: usize,
    region: Option<usize>,
    dirty: bool,
    // 本地端口和整棵子树的计数均以设备数表示。
    terminal: i64,
    served: i64,
    min_port: Power,
    demand: i64,
    grants: i64,
    pending: [i64; 2],
    limited: bool,
}

#[derive(Default)]
pub(super) struct Tree {
    nodes: Vec<Node>,
    order: Vec<usize>,
    local: Vec<usize>,
    trunks: Vec<usize>,
    changes: Vec<usize>,
    limited: usize,
    seen: Vec<bool>,
    touched: Vec<usize>,
}

impl Tree {
    pub fn build(grid: &Grid) -> Option<Self> {
        let spec = grid.spec();
        let [source] = spec.sources.as_slice() else {
            return None;
        };
        if source.kind != SourceKind::Free
            || !spec.stores.is_empty()
            || grid.topology().source_status[0] != TermStatus::Ok
            || spec.links.len() + 1 != spec.nodes
        {
            return None;
        }
        let mut neighbors = vec![Vec::new(); spec.nodes];
        for (e, link) in spec.links.iter().enumerate() {
            if !matches!(link.kind, LinkKind::Cable { .. }) || !grid.topology().link_usable(link) {
                return None;
            }
            neighbors[link.a].push((link.b, e));
            neighbors[link.b].push((link.a, e));
        }
        let root = source.port.node;
        let mut nodes = (0..spec.nodes)
            .map(|_| Node {
                parent: usize::MAX,
                min_port: Power::MAX,
                ..Node::default()
            })
            .collect::<Vec<_>>();
        let mut order = vec![root];
        nodes[root].parent = root;
        let mut pos = 0;
        while pos < order.len() {
            let n = order[pos];
            pos += 1;
            for &(child, edge) in &neighbors[n] {
                if nodes[child].parent == usize::MAX {
                    nodes[child].parent = n;
                    nodes[child].edge = edge;
                    nodes[child].depth = nodes[n].depth + 1;
                    order.push(child);
                }
            }
        }
        // 连通且边数恰为节点数减一，排除了环、重边和自环。
        if order.len() != spec.nodes {
            return None;
        }
        let mut trunk = vec![false; spec.nodes];
        for &n in order[1..].iter().rev() {
            if neighbors[n].len() > 2 || trunk[n] {
                trunk[nodes[n].parent] = true;
            }
        }
        let mut regions = 0;
        for &n in &order[1..] {
            if !trunk[n] {
                nodes[n].region = nodes[nodes[n].parent].region.or_else(|| {
                    regions += 1;
                    Some(regions - 1)
                });
            }
        }
        Some(Self {
            nodes,
            order,
            seen: vec![false; regions],
            ..Self::default()
        })
    }

    pub fn edges(&self) -> usize {
        self.nodes.len() - 1
    }

    pub fn regions(&self) -> usize {
        self.seen.len()
    }

    pub fn touched(&self) -> usize {
        self.touched.len()
    }

    pub fn upstream(&self, node: usize) -> Option<(usize, usize)> {
        let n = &self.nodes[node];
        (n.parent != node).then_some((n.parent, n.edge))
    }

    pub fn change(&mut self, node: usize, demand: i64, limit: Power, granted: i64) {
        let n = &mut self.nodes[node];
        n.terminal += demand;
        n.served += granted;
        // 保守保存最窄口径。共用端口即使跨页、跨组也不能超发。
        n.min_port = if n.terminal == 0 {
            Power::MAX
        } else {
            n.min_port.min(limit)
        };
        n.pending[0] += demand;
        n.pending[1] += granted;
        self.mark(node);
    }

    pub fn adjust(&mut self, node: usize, delta: i64) -> Option<()> {
        let n = self.nodes.get(node)?;
        let served = n.served.checked_add(delta)?;
        (0..=n.terminal).contains(&served).then_some(())?;
        self.change(node, 0, Power::MAX, delta);
        Some(())
    }

    // 先标到本区入口。区内换班时，入口的需求与授权总量都不变就不动干线。
    fn mark(&mut self, mut node: usize) {
        let region = self.nodes[node].region;
        let work = if region.is_some() {
            &mut self.local
        } else {
            &mut self.trunks
        };
        while !self.nodes[node].dirty && self.nodes[node].region == region {
            work.push(node);
            self.nodes[node].dirty = true;
            node = self.nodes[node].parent;
        }
    }

    /// 末级区域先独立结算，只将非零差量传给共享干线。区域内、干线上均由叶到根。
    pub fn settle(&mut self, grid: &Grid, q: Power) -> bool {
        self.changes.clear();
        for r in self.touched.drain(..) {
            self.seen[r] = false;
        }
        self.settle_part(grid, q, true);
        self.settle_part(grid, q, false);
        self.limited == 0
    }
}
