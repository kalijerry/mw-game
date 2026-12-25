//! 只判定谁分得到电，不找每一份电从哪台发电机来。
//!
//! 一组申请能不能同时供上，与先后无关，只看每片子树最多能往外送多少：自己的电源加上
//! 各子树送来的，减去本地已批准的申请，再受上游电缆限制。需要送进来的量超过电缆就供不上。
//! 新批准一份申请只需沿父链减去它，遇到本来就送不完的电缆即可停下，不必搜索电源。
//! 主干很长的树改用 [`Headroom`]，不逐格走；两者答案相同。
//! 大多数申请每次都能供上，可以先整批记下，从叶到根只汇总一遍。

mod parallel;
mod ports;

use super::chains::Headroom;
use super::compact::{Branch, MAX_TOTAL};
use super::{Terminal, Tree, NONE};
use crate::{AllocInput, LoadReq, LoadResult, PageExecutor, Power, TermStatus, Topology, Wait};
use parallel::{gather_parallel, init_buffers, prefix_parallel, Claims};
use ports::StampedPorts;
use std::ops::Range;
use std::sync::atomic::AtomicI64;

/// [`Tree::grants`] 可跨步复用的临时缓冲。
#[derive(Default)]
pub(in crate::scheduled) struct GrantsScratch {
    spare: Vec<AtomicI64>,
    spare_view: Vec<i64>,
    gather_tasks: Vec<Range<usize>>,
    trail: Vec<(u32, i64)>,
    ports: StampedPorts,
    claims: Claims,
    pub short: Vec<usize>,
    pub served: Vec<AtomicI64>,
    served_len: usize,
    served_view: Vec<i64>,
    headroom: Headroom,
}

impl GrantsScratch {
    /// 与上次缓存的 `served` 逐项对比（免拷贝）。
    pub(in crate::scheduled) fn served_eq(&mut self, other: &mut [AtomicI64]) -> bool {
        let cur = &mut self.served[..self.served_len];
        cur.len() == other.len()
            && cur
                .iter_mut()
                .zip(other)
                .all(|(a, b)| *a.get_mut() == *b.get_mut())
    }

    /// 仅在缓存未命中时把原子切片复制成普通 `&[i64]` 供 `solve_served` 使用。
    pub(in crate::scheduled) fn served_slice(&mut self) -> &[i64] {
        self.served_view.clear();
        self.served_view.extend(
            self.served[..self.served_len]
                .iter_mut()
                .map(|x| *x.get_mut()),
        );
        &self.served_view
    }
}

struct Surplus<'a> {
    branches: &'a [Branch],
    spare: &'a mut [AtomicI64],
    trail: &'a mut Vec<(u32, i64)>,
}

impl Surplus<'_> {
    fn gather(&mut self) -> bool {
        let mut enough = true;
        for at in (0..self.branches.len()).rev() {
            let b = &self.branches[at];
            let spare = *self.spare[at].get_mut();
            enough &= spare >= -b.capacity;
            if b.parent != NONE {
                *self.spare[b.parent as usize].get_mut() += spare.min(b.capacity);
            }
        }
        enough
    }

    fn grant(&mut self, node: usize, demand: Power) -> bool {
        self.trail.clear();
        let (mut at, mut less) = (node, demand as i64);
        loop {
            let b = &self.branches[at];
            let before = *self.spare[at].get_mut();
            let after = before - less;
            *self.spare[at].get_mut() = after;
            self.trail.push((at as u32, less));
            if after < -b.capacity {
                for &(at, less) in self.trail.iter() {
                    *self.spare[at as usize].get_mut() += less;
                }
                return false;
            }
            less = before.min(b.capacity) - after.min(b.capacity);
            if less == 0 || b.parent == NONE {
                return true;
            }
            at = b.parent as usize;
        }
    }
}

impl Tree {
    /// 把折叠树每个节点上此刻的供给之和写入 `out`。大到可能溢出时返回 `None`。
    pub(in crate::scheduled) fn fill_supply(
        &self,
        input: &AllocInput,
        out: &mut Vec<i64>,
    ) -> Option<()> {
        out.clear();
        out.resize(self.compact.branches.len(), 0);
        let mut total: Power = 0;
        for &terminal in &self.order {
            let (port, left) = terminal.offer(input);
            total = total.checked_add(left).filter(|&t| t <= MAX_TOTAL)?;
            out[self.place(port.node)] += left as i64;
        }
        Some(())
    }

    /// 按申请先后逐项判定能否整份供上，与完整求解批准的申请相同。不支持多端口储能。
    ///
    /// 前 `sure` 项当作都能供上，一起判定，猜错时返回 `None`；其余逐项判定。
    pub(in crate::scheduled) fn grants(
        &self,
        topo: &Topology,
        loads: &[LoadReq],
        supply: &[i64],
        sure: usize,
        scratch: &mut GrantsScratch,
        pool: &impl PageExecutor,
    ) -> Option<Vec<LoadResult>> {
        let branches = self.compact.branches.as_slice();
        let n = branches.len();
        let GrantsScratch {
            spare,
            spare_view,
            gather_tasks,
            trail,
            ports,
            claims,
            short,
            served,
            served_len,
            headroom,
            ..
        } = scratch;
        init_buffers(spare, served, supply, pool);
        served.truncate(n);
        *served_len = n;
        trail.clear();
        ports.reset(n);
        short.clear();
        let (mut results, mut held, seeded, start) = match prefix_parallel(
            self,
            topo,
            loads,
            supply,
            sure,
            &mut spare[..n],
            &mut served[..n],
            ports,
            claims,
            pool,
        ) {
            Some((mut out, h)) => {
                out.reserve(loads.len() - out.len());
                (out, h, true, sure)
            }
            None => {
                init_buffers(spare, served, supply, pool);
                ports.reset(n);
                (Vec::with_capacity(loads.len()), 0, false, 0)
            }
        };
        let mut use_headroom = false;
        for (i, load) in loads.iter().enumerate().skip(start) {
            if i == sure {
                let ok = if let Some(split) = self.compact.split() {
                    gather_parallel(branches, &mut spare[..n], split, gather_tasks, pool)
                } else {
                    Surplus {
                        branches,
                        spare: &mut spare[..n],
                        trail,
                    }
                    .gather()
                };
                if !ok {
                    return None;
                }
                if self.deep {
                    spare_view.clear();
                    spare_view.extend(spare[..n].iter_mut().map(|x| *x.get_mut()));
                    headroom.reset(self.chains(), branches, spare_view);
                    use_headroom = true;
                }
            }
            let status = topo.load_status(load);
            let wait = if status != TermStatus::Ok {
                Wait::Status(status)
            } else {
                let node = self.place(load.port.node);
                if seeded {
                    claims.seed_port(node, ports, loads, &results);
                }
                let left = ports.left(node, load.port);
                if load.demand > *left {
                    Wait::PortLimit
                } else if load.demand == 0 {
                    Wait::None
                } else if i >= sure
                    && !if load.demand > MAX_TOTAL {
                        false
                    } else if use_headroom {
                        headroom.grant(self.chains(), node, load.demand as i64)
                    } else {
                        Surplus {
                            branches,
                            spare: &mut spare[..n],
                            trail,
                        }
                        .grant(node, load.demand)
                    }
                {
                    short.push(i);
                    Wait::SourceShort
                } else {
                    if i < sure {
                        held = held.checked_add(load.demand).filter(|&h| h <= MAX_TOTAL)?;
                        *spare[node].get_mut() -= load.demand as i64;
                    }
                    *left -= load.demand;
                    *served[node].get_mut() += load.demand as i64;
                    Wait::None
                }
            };
            results.push(LoadResult {
                id: load.id,
                granted: if wait == Wait::None { load.demand } else { 0 },
                wait,
            });
        }
        if sure == loads.len() {
            let ok = if let Some(split) = self.compact.split() {
                gather_parallel(branches, &mut spare[..n], split, gather_tasks, pool)
            } else {
                Surplus {
                    branches,
                    spare: &mut spare[..n],
                    trail,
                }
                .gather()
            };
            if !ok {
                return None;
            }
        }
        Some(results)
    }

    /// 接线有分岔。一条直线另有整段推进的窗口，那里报的停电原因按申请先后定。
    pub(in crate::scheduled) fn forks(&self) -> bool {
        self.wires
            .iter()
            .any(|w| w.children + u32::from(w.parent != NONE) > 2)
    }
}

impl Terminal {
    /// 这个电源或储能的端口，以及此刻最多能放出多少。
    pub(super) fn offer(self, input: &AllocInput) -> (crate::Port, Power) {
        let (port, left) = match self {
            Terminal::Source(i) => {
                let s = &input.spec.sources[i];
                (s.port, input.source_avail[i].min(s.max_output))
            }
            Terminal::Store(i) => (input.spec.stores[i].port, input.store_avail[i]),
        };
        (port, left.min(port.capacity()))
    }
}
