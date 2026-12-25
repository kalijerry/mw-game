//! Ordered residual routing on many-source forests. DFS numbers put each
//! subtree in one interval, so the child summaries need no per-node lists.
//! Stores discharge as ordinary ranked supplies, then charge from what is left.
mod causes;
mod chains;
mod charge;
mod compact;
mod direct;
mod dispatch;
mod grants;
mod paths;
mod regions;
mod residual;
mod served;
mod split;

use crate::components::{Components, Graph};
use crate::{Grid, LoadReq, PageExecutor, TermStatus};
use chains::Chains;
use compact::{Compact, Wire};
pub(super) use grants::GrantsScratch;
use paths::Paths;
pub(super) use served::ServedScratch;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

/// 深树上两种算法各有坏情况：分级计划每笔申请要沿父链走几遍，通用求解在
/// 缆段大量卡住时会对每个负载试遍所有供给。一般情况通用求解更快，所以先
/// 让它在这个工作量内试，超了再换分级计划；两者结果逐字段相同。
const DEEP: u32 = 1024;
const BUDGET: u64 = 2_000_000;
const BUDGET_PER_ITEM: u64 = 4;

const NONE: u32 = u32::MAX;

#[derive(Clone, Copy)]
struct State {
    // Positive in the upward search direction (load towards source).
    flow: i64,
    local: u32,
    best: u32,
}

const EMPTY: State = State {
    flow: 0,
    local: NONE,
    best: NONE,
};

/// A dischargeable terminal, by its index in the grid.
#[derive(Clone, Copy)]
enum Terminal {
    Source(usize),
    Store(usize),
}

pub(super) struct Tree {
    /// Grid node to depth-first number.
    index: Vec<u32>,
    wires: Vec<Wire>,
    /// Nodes that hold a terminal or have asked for power on this layout.
    pinned: Vec<AtomicBool>,
    compact: Compact,
    /// `Compact::rebuild` 复用的临时数组，避免每次扩点重分配。
    before: Vec<u32>,
    /// 尚未固定的树节点数；归零后 `fold` 直接返回。
    unpinned: usize,
    /// 用到才拆，接线变了重拆。
    chains: OnceLock<Chains>,
    // Sorted once by priority, sources before stores and then by index,
    // independent of current fuel and charge.
    order: Vec<Terminal>,
    /// 树深超过 `DEEP`。
    deep: bool,
    /// 超过一次预算后直接走分级计划，直到拓扑变化重建计划。只影响快慢。
    gave_up: bool,
}

impl Tree {
    pub(super) fn build(grid: &Grid) -> Option<Self> {
        let spec = grid.spec();
        if spec.sources.len() < 64
            || spec.links.is_empty()
            || spec.links.len() >= spec.nodes
            || u32::try_from(spec.nodes).is_err()
            || u32::try_from(spec.sources.len() + spec.stores.len()).is_err()
        {
            return None;
        }
        let graph = Graph::new(spec, grid.topology());
        // A summary refresh scans the direct children. Leave wide hubs to
        // the existing dispatcher, which can consume adjacent ranks cheaply.
        if graph.adj.len() != spec.nodes || graph.adj.iter().any(|list| list.len() > 32) {
            return None;
        }
        let nodes = Components::new(&graph.adj).into_forest()?;
        let index: Vec<_> = nodes.iter().map(|v| v.first as u32).collect();
        let mut wires = vec![
            Wire {
                parent: NONE,
                end: 0,
                edge: NONE,
                children: 0,
                capacity: 0
            };
            nodes.len()
        ];
        for v in nodes {
            let w = &mut wires[v.first];
            w.end = v.end as u32;
            if v.parent != usize::MAX {
                w.parent = index[v.parent];
                w.edge = v.edge as u32;
                w.capacity = spec.links[v.edge].capacity;
            }
        }
        let mut depth = vec![0u32; wires.len()];
        for i in 0..wires.len() {
            let parent = wires[i].parent as usize;
            if wires[i].parent != NONE {
                wires[parent].children += 1;
                depth[i] = depth[parent] + 1;
            }
        }
        let deep = depth.iter().any(|&d| d > DEEP);
        let topo = grid.topology();
        let sources = (0..spec.sources.len())
            .filter(|&i| topo.source_status[i] == TermStatus::Ok)
            .map(Terminal::Source);
        // Retired stores keep their slot but leave the grid.
        let stores = (0..spec.stores.len())
            .filter(|&i| topo.store_status[i] == TermStatus::Ok)
            .map(Terminal::Store);
        let mut order: Vec<_> = sources.chain(stores).collect();
        order.sort_by_key(|&t| match t {
            Terminal::Source(i) => spec.sources[i].priority,
            Terminal::Store(i) => spec.stores[i].priority,
        });
        let mut pinned: Vec<AtomicBool> =
            (0..wires.len()).map(|_| AtomicBool::new(false)).collect();
        let mut unpinned = wires.len();
        for &terminal in &order {
            let port = match terminal {
                Terminal::Source(i) => spec.sources[i].port,
                Terminal::Store(i) => spec.stores[i].port,
            };
            let slot = pinned[index[port.node] as usize].get_mut();
            if !std::mem::replace(slot, true) {
                unpinned -= 1;
            }
        }
        Some(Self {
            index,
            wires,
            pinned,
            compact: Compact::default(),
            before: Vec::new(),
            unpinned,
            chains: OnceLock::new(),
            order,
            deep,
            gave_up: false,
        })
    }

    /// Give every requesting node its own place in the folded tree. Machines
    /// ask from the same nodes over and over, so this soon stops changing.
    /// Returns whether the folded numbering changed.
    pub(super) fn fold(
        &mut self,
        loads: &[LoadReq],
        links: usize,
        pool: &impl PageExecutor,
    ) -> bool {
        let mut stale = self.compact.index.is_empty();
        if self.unpinned > 0 {
            if loads.len() >= 16_384 && !stale {
                let any_stale = AtomicBool::new(false);
                let newly = std::sync::atomic::AtomicUsize::new(0);
                let index = &self.index;
                let pinned = &self.pinned;
                let compact_index = &self.compact.index;
                let _ = pool.generate(loads.len().div_ceil(4096), 1, |chunk| {
                    let start = chunk * 4096;
                    let end = (start + 4096).min(loads.len());
                    for load in &loads[start..end] {
                        let Some(&at) = index.get(load.port.node) else {
                            continue;
                        };
                        let at = at as usize;
                        // 稳态绝大多数节点已固定，先只读判断避免缓存行写入抖动。
                        if pinned[at].load(Ordering::Relaxed) {
                            continue;
                        }
                        if !pinned[at].swap(true, Ordering::Relaxed) {
                            newly.fetch_add(1, Ordering::Relaxed);
                            if compact_index.get(at) == Some(&NONE) {
                                any_stale.store(true, Ordering::Relaxed);
                            }
                        }
                    }
                });
                self.unpinned -= newly.into_inner();
                stale |= any_stale.into_inner();
            } else {
                for load in loads {
                    let Some(&at) = self.index.get(load.port.node) else {
                        continue;
                    };
                    let at = at as usize;
                    if !std::mem::replace(self.pinned[at].get_mut(), true) {
                        self.unpinned -= 1;
                        stale |= self.compact.index.get(at) == Some(&NONE);
                        if self.unpinned == 0 {
                            break;
                        }
                    }
                }
            }
        }
        if stale {
            self.compact
                .rebuild(&self.wires, &self.pinned, links, &mut self.before, pool);
            self.chains = OnceLock::new();
        }
        stale
    }

    fn chains(&self) -> &Chains {
        (self.chains).get_or_init(|| Chains::new(&self.compact.branches))
    }

    /// Where a grid node sits in the folded tree. Only for pinned nodes.
    fn place(&self, node: usize) -> usize {
        self.compact.index[self.index[node] as usize] as usize
    }
}
