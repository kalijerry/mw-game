//! 只判定谁分得到电，不找每一份电从哪台发电机来。
//!
//! 一组申请能不能同时供上，与先后无关，只看每片子树最多能往外送多少：自己的电源加上
//! 各子树送来的，减去本地已批准的申请，再受上游电缆限制。需要送进来的量超过电缆就供不上。
//! 新批准一份申请只需沿父链减去它，遇到本来就送不完的电缆即可停下，不必搜索电源。
//! 主干很长的树改用 [`Headroom`]，不逐格走；两者答案相同。
//! 大多数申请每次都能供上，可以先整批记下，从叶到根只汇总一遍。

mod surplus;

use super::chains::Headroom;
use super::compact::MAX_TOTAL;
use super::{Terminal, Tree, NONE};
use crate::scheduled::PAGE;
use crate::solve::Ports;
use crate::{AllocInput, LoadReq, LoadResult, PageExecutor, Power, TermStatus, Topology, Wait};
use surplus::Surplus;

/// [`Tree::grants`] 可跨步复用的临时缓冲。
pub(in crate::scheduled) struct GrantsScratch {
    spare: Vec<i64>,
    trail: Vec<(u32, i64)>,
    ports: Ports,
    pub short: Vec<usize>,
    pub served: Vec<i64>,
    pub all_ok: bool,
    headroom: Headroom,
}

impl Default for GrantsScratch {
    fn default() -> Self {
        Self {
            spare: Vec::new(),
            trail: Vec::new(),
            ports: Ports::new(0),
            short: Vec::new(),
            served: Vec::new(),
            all_ok: false,
            headroom: Headroom::default(),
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
        let len = self.compact.branches.len();
        if out.len() != len {
            out.clear();
            out.resize(len, 0);
        } else {
            out.fill(0);
        }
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
    #[allow(clippy::too_many_arguments)]
    pub(in crate::scheduled) fn grants(
        &self,
        topo: &Topology,
        loads: &[LoadReq],
        supply: &[i64],
        sure: usize,
        scratch: &mut GrantsScratch,
        results: &mut Vec<LoadResult>,
        pool: &impl PageExecutor,
    ) -> Option<()> {
        let branches = self.compact.branches.as_slice();
        let GrantsScratch {
            spare,
            trail,
            ports,
            short,
            served,
            all_ok,
            headroom,
        } = scratch;
        spare.clear();
        spare.extend_from_slice(supply);
        trail.clear();
        ports.reset(branches.len());
        short.clear();
        *all_ok = true;
        if served.len() != branches.len() {
            served.clear();
            served.resize(branches.len(), 0);
        } else {
            served.fill(0);
        }
        let mut held: Power = 0;
        let mut use_headroom = false;
        let mut walk_budget = if self.deep {
            branches.len().max(4096)
        } else {
            usize::MAX
        };
        results.clear();
        let parallel_prep = loads.len() >= 4 * PAGE;
        if parallel_prep {
            results.resize(
                loads.len(),
                LoadResult {
                    id: 0,
                    granted: 0,
                    wait: Wait::None,
                },
            );
            // 大批次并行完成状态检查与节点映射；借 `id` 暂存折叠节点号，下一步立即还原。
            pool.for_each(results, PAGE, |base, page| {
                for (res, load) in page.iter_mut().zip(&loads[base..]) {
                    let status = topo.load_status(load);
                    if status != TermStatus::Ok {
                        *res = LoadResult {
                            id: load.id,
                            granted: 0,
                            wait: Wait::Status(status),
                        };
                    } else {
                        // 即使 `demand == 0` 也须映射节点并进入串行循环登记首见端口容量。
                        *res = LoadResult {
                            id: self.place(load.port.node),
                            granted: load.demand,
                            wait: Wait::None,
                        };
                    }
                }
            });
        } else {
            results.reserve(loads.len().saturating_sub(results.capacity()));
        }
        for (i, load) in loads.iter().enumerate() {
            if i == sure {
                let mut surplus = Surplus {
                    branches,
                    spare,
                    trail,
                };
                if !surplus.gather() {
                    return None;
                }
            }
            let node = if parallel_prep {
                let res = &mut results[i];
                if res.wait != Wait::None {
                    if !matches!(res.wait, Wait::Status(_)) {
                        *all_ok = false;
                    }
                    continue;
                }
                let node = res.id;
                res.id = load.id;
                node
            } else {
                let status = topo.load_status(load);
                if status != TermStatus::Ok {
                    results.push(LoadResult {
                        id: load.id,
                        granted: 0,
                        wait: Wait::Status(status),
                    });
                    continue;
                }
                self.place(load.port.node)
            };
            let left = ports.left(node, load.port);
            let wait = if load.demand > *left {
                Wait::PortLimit
            } else if load.demand == 0 {
                Wait::None
            } else if i >= sure
                && !if load.demand > MAX_TOTAL {
                    false
                } else if use_headroom {
                    headroom.grant(self.chains(), node, load.demand as i64)
                } else if let Some(ok) = (Surplus {
                    branches,
                    spare,
                    trail,
                })
                .grant_within(node, load.demand, &mut walk_budget)
                {
                    ok
                } else {
                    headroom.reset(self.chains(), branches, spare, pool);
                    use_headroom = true;
                    headroom.grant(self.chains(), node, load.demand as i64)
                }
            {
                short.push(i);
                Wait::SourceShort
            } else {
                if i < sure {
                    held = held.checked_add(load.demand).filter(|&h| h <= MAX_TOTAL)?;
                    spare[node] -= load.demand as i64;
                }
                *left -= load.demand;
                served[node] += load.demand as i64;
                Wait::None
            };
            if wait != Wait::None {
                *all_ok = false;
            }
            if parallel_prep {
                if wait != Wait::None {
                    results[i].granted = 0;
                    results[i].wait = wait;
                }
            } else {
                results.push(LoadResult {
                    id: load.id,
                    granted: if wait == Wait::None { load.demand } else { 0 },
                    wait,
                });
            }
        }
        *all_ok &= !ports.conflict && short.is_empty();
        if sure == loads.len() {
            let mut surplus = Surplus {
                branches,
                spare,
                trail,
            };
            if !surplus.gather() {
                return None;
            }
        }
        Some(())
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
