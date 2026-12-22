//! 连通块里只剩一路供给、又不够一整批时，这批一定失败，原因只取决于路径上
//! 最紧的那段缆。按节点记下“到这路供给的最小余量和缆段”，缺电的深电网里
//! 每笔申请摊下来是常数时间，而不是沿树走一遍。通用求解有同样的缓存。

use super::{Paths, NONE};
use crate::Power;

/// 一条路上的最小余量（以供给量封顶）和从负载端数起第一段达到它的缆。
#[derive(Clone, Copy)]
struct Narrow {
    room: i128,
    cut: Option<usize>,
}

impl Narrow {
    fn through(self, edge: usize, residual: i128) -> Self {
        // 同样窄时取离负载更近的这一段。
        if residual <= self.room && (residual < self.room || self.cut.is_some()) {
            Self {
                room: residual,
                cut: Some(edge),
            }
        } else {
            self
        }
    }
}

#[derive(Default)]
pub(super) struct Shortfall {
    /// 每个节点的缓存和它所属的那一轮。第一次用到时才分配：多数电网不缺电。
    nodes: Vec<(u64, Narrow)>,
    /// 每个连通块当前这一轮对应的供给和它的可放量；轮次 0 表示已作废。
    /// 可放量要单独记：多端口储能的限额可能被别的连通块用掉。
    groups: Vec<(u64, usize, Power)>,
    round: u64,
    walk: Vec<usize>,
}

impl Shortfall {
    /// 有电送出后缆上余量变了，这个连通块的缓存全部作废。
    pub(super) fn forget(&mut self, group: usize) {
        if let Some(slot) = self.groups.get_mut(group) {
            *slot = (0, NONE, 0);
        }
    }

    /// 从 `load` 到唯一供给（排名 `rank`，在节点 `source`，还能放出 `have`）
    /// 的瓶颈缆段；路上不比 `have` 窄时返回 `None`。
    pub(super) fn cut(
        &mut self,
        paths: &Paths,
        load: usize,
        rank: usize,
        source: usize,
        have: Power,
    ) -> Option<usize> {
        let group = paths.branches[load].root;
        if self.nodes.is_empty() {
            let blank = Narrow { room: 0, cut: None };
            self.nodes = vec![(0, blank); paths.branches.len()];
            self.groups =
                vec![(0, NONE, 0); paths.branches.iter().map(|b| b.root + 1).max().unwrap_or(0)];
        }
        let (round, cached, amount) = self.groups[group];
        if round == 0 || cached != rank || amount != have {
            self.start(paths, group, rank, source, have);
        }
        let round = self.groups[group].0;
        let mut at = load;
        while self.nodes[at].0 != round {
            self.walk.push(at);
            at = paths.branches[at].parent;
        }
        let mut narrow = self.nodes[at].1;
        while let Some(node) = self.walk.pop() {
            let b = &paths.branches[node];
            narrow = narrow.through(b.edge, b.capacity - paths.state[node].flow);
            self.nodes[node] = (round, narrow);
        }
        narrow.cut
    }

    // 先填供给到根的这条链，之后任何节点往上走都会碰到它。
    fn start(&mut self, paths: &Paths, group: usize, rank: usize, source: usize, have: Power) {
        self.round += 1;
        self.groups[group] = (self.round, rank, have);
        let mut narrow = Narrow {
            room: i128::from(have),
            cut: None,
        };
        let mut at = source;
        self.nodes[at] = (self.round, narrow);
        while paths.branches[at].parent != NONE {
            let b = &paths.branches[at];
            narrow = narrow.through(b.edge, b.capacity + paths.state[at].flow);
            at = b.parent;
            self.nodes[at] = (self.round, narrow);
        }
    }
}
