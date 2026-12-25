//! Ranked residual dispatch. Only a fully delivered request changes the
//! active supply lists. Partial routes are reversible in exact reverse order.
//!
//! 多端口储能的每个口是一路供给，几个口另外共用一份整台限额。限额见底的口在
//! 被找到时才从路径表里摘掉，记成一步“取走 0”，和取电一起按相反顺序撤回。

use super::charge::charge;
use super::compact::MAX_TOTAL;
use super::{Paths, Terminal, Tree, BUDGET, BUDGET_PER_ITEM, EMPTY, NONE};
use crate::route::Method;
use crate::shared::Pools;
use crate::solve::allocate_within;
use crate::supplies::Supplies;
use crate::{AllocInput, Allocation, Power, Wait};

mod pooled;
mod request;

pub(super) struct Supply {
    pub(super) terminal: Terminal,
    pub(super) node: usize,
    pub(super) left: Power,
    next: u32,
}

struct Draw {
    rank: usize,
    join: usize,
    /// 0 表示这个口因整台限额见底被摘掉，没有取电。
    amount: Power,
    cut: Option<u32>,
}

struct Dispatch<'a> {
    active: Supplies,
    supplies: Vec<Supply>,
    paths: Paths<'a>,
    trial: Vec<Draw>,
    pools: Pools,
}

impl Tree {
    pub(in crate::scheduled) fn solve(
        &mut self,
        input: &AllocInput,
        pool: &impl crate::PageExecutor,
    ) -> Option<Allocation> {
        if self.deep && !self.gave_up {
            let items = (input.spec.nodes + input.loads.len()) as u64;
            let budget = BUDGET + BUDGET_PER_ITEM * items;
            if let Some(found) = allocate_within(input, Method::Flow, budget) {
                return Some(found);
            }
            self.gave_up = true;
        }
        let mut supplies = self.offers(input)?;
        // A single short source benefits from the general solver's
        // all-load shortfall cache.
        if supplies.len() < 2 {
            return None;
        }
        self.fold(input.loads, input.spec.links.len(), pool);
        let tree = &*self;
        let branches = tree.compact.branches.as_slice();
        let mut out = blank(input);
        for s in &mut supplies {
            s.node = tree.place(s.node);
        }
        let active = tree.active(&supplies);
        let mut pools = Pools::discharge(input);
        for (rank, s) in supplies.iter().enumerate() {
            let root = branches[s.node].root as usize;
            if let Terminal::Store(i) = s.terminal {
                pools.join(i, rank, root);
            }
        }
        let mut paths = Paths {
            branches,
            state: vec![EMPTY; branches.len()],
        };
        for (rank, s) in supplies.iter_mut().enumerate().rev() {
            s.next = std::mem::replace(&mut paths.state[s.node].local, rank as u32);
        }
        for i in (0..paths.state.len()).rev() {
            paths.refresh(i);
        }
        let mut dispatch = Dispatch {
            active,
            supplies,
            paths,
            trial: Vec::new(),
            pools,
        };
        out.loads = crate::solve::serve_at(
            input,
            branches.len(),
            |node| tree.place(node),
            |load| dispatch.request(tree.place(load.port.node), load.demand, &mut out),
        );
        let used = dispatch.paths.state.iter().map(|s| s.flow.abs()).collect();
        tree.finish(input, &mut dispatch.supplies, used, &mut out);
        Some(out)
    }

    /// 此刻还拿得出电的供给，按次序写入 `supplies`。总量大到可能溢出时返回 `None`。
    pub(super) fn offers_into(&self, input: &AllocInput, supplies: &mut Vec<Supply>) -> Option<()> {
        supplies.clear();
        let mut total: Power = 0;
        supplies.reserve(self.order.len().saturating_sub(supplies.capacity()));
        for &terminal in &self.order {
            let (port, left) = terminal.offer(input);
            if left != 0 {
                total = total.checked_add(left)?;
                supplies.push(Supply {
                    terminal,
                    node: port.node,
                    left,
                    next: NONE,
                });
            }
        }
        (total <= MAX_TOTAL).then_some(())
    }

    /// 此刻还拿得出电的供给，按次序排列。总量大到可能溢出时返回 `None`。
    pub(super) fn offers(&self, input: &AllocInput) -> Option<Vec<Supply>> {
        let mut supplies = Vec::new();
        self.offers_into(input, &mut supplies)?;
        Some(supplies)
    }

    /// 各片电网里还有剩余的供给。
    pub(super) fn active(&self, supplies: &[Supply]) -> Supplies {
        let mut active = Supplies::new(self.compact.roots.len(), supplies.len());
        for (rank, s) in supplies.iter().enumerate().filter(|(_, s)| s.left != 0) {
            active.append(self.compact.branches[s.node].root as usize, rank);
        }
        active
    }

    /// Charging adds to what delivery already uses and never reverses it.
    pub(super) fn finish(
        &self,
        input: &AllocInput,
        supplies: &mut [Supply],
        mut used: Vec<i64>,
        out: &mut Allocation,
    ) {
        charge(self, input, supplies, &mut used, out);
        out.link_used = (self.compact.owner.iter())
            .map(|at| {
                let at = at.load(std::sync::atomic::Ordering::Relaxed);
                used.get(at as usize).map_or(0, |&flow| flow as Power)
            })
            .collect();
    }

    /// 复用 `used` 切片和 `out.link_used` 缓冲执行充电与线路回填，大网并行写回 `link_used`。
    pub(super) fn finish_slice(
        &self,
        input: &AllocInput,
        supplies: &mut [Supply],
        used: &mut [i64],
        out: &mut Allocation,
        pool: &impl crate::PageExecutor,
    ) {
        charge(self, input, supplies, used, out);
        let owner = &self.compact.owner;
        out.link_used.resize(owner.len(), 0);
        if owner.len() >= 16_384 {
            pool.for_each(&mut out.link_used, 2048, |base, chunk| {
                for (dst, at) in chunk.iter_mut().zip(&owner[base..]) {
                    let at = at.load(std::sync::atomic::Ordering::Relaxed);
                    *dst = used.get(at as usize).map_or(0, |&flow| flow as Power);
                }
            });
        } else {
            for (dst, at) in out.link_used.iter_mut().zip(owner) {
                let at = at.load(std::sync::atomic::Ordering::Relaxed);
                *dst = used.get(at as usize).map_or(0, |&flow| flow as Power);
            }
        }
    }
}

pub(super) fn blank(input: &AllocInput) -> Allocation {
    Allocation {
        source_out: vec![0; input.spec.sources.len()],
        store_out: vec![0; input.spec.stores.len()],
        store_in: vec![0; input.spec.stores.len()],
        ..Allocation::default()
    }
}

pub(super) fn blank_into(input: &AllocInput, out: &mut Allocation) {
    out.loads.clear();
    out.source_out.clear();
    out.source_out.resize(input.spec.sources.len(), 0);
    out.store_out.clear();
    out.store_out.resize(input.spec.stores.len(), 0);
    out.store_in.clear();
    out.store_in.resize(input.spec.stores.len(), 0);
}

impl Allocation {
    pub(super) fn output(&mut self, terminal: Terminal) -> &mut Power {
        match terminal {
            Terminal::Source(i) => &mut self.source_out[i],
            Terminal::Store(i) => &mut self.store_out[i],
        }
    }
}
