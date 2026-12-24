//! 只判定谁分得到电，不找每一份电从哪台发电机来。
//!
//! 一组申请能不能同时供上，与先后无关，只看每片子树最多能往外送多少：自己的电源加上
//! 各子树送来的，减去本地已批准的申请，再受上游电缆限制。需要送进来的量超过电缆就供不上。
//! 新批准一份申请只需沿父链减去它，遇到本来就送不完的电缆即可停下，不必搜索电源。
//! 主干很长的树改用 [`Headroom`]，不逐格走；两者答案相同。
//! 大多数申请每次都能供上，可以先整批记下，从叶到根只汇总一遍。

use super::chains::Headroom;
use super::compact::{Branch, MAX_TOTAL};
use super::{Terminal, Tree, NONE};
use crate::solve::Ports;
use crate::{AllocInput, LoadReq, LoadResult, Power, TermStatus, Topology, Wait};

/// [`Tree::grants`] 可跨步复用的临时缓冲。
pub(in crate::scheduled) struct GrantsScratch {
    spare: Vec<i64>,
    trail: Vec<(u32, i64)>,
    ports: Ports,
    pub short: Vec<usize>,
    pub served: Vec<i64>,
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
            headroom: Headroom::default(),
        }
    }
}

struct Surplus<'a> {
    branches: &'a [Branch],
    /// 每片子树在不计上游电缆时还能往外送多少，负数是需要送进来的量。
    /// 汇总之前只计本节点。
    spare: &'a mut Vec<i64>,
    /// 本次试批沿途减去的量，供不上时原样加回。
    trail: &'a mut Vec<(u32, i64)>,
}

impl Surplus<'_> {
    /// 从叶到根汇总一遍，返回目前记下的申请能否全部供上。
    fn gather(&mut self) -> bool {
        let mut enough = true;
        for at in (0..self.branches.len()).rev() {
            let b = &self.branches[at];
            let spare = self.spare[at];
            // 根的上游没有电缆，容量记为零。
            enough &= spare >= -b.capacity;
            if b.parent != NONE {
                self.spare[b.parent as usize] += spare.min(b.capacity);
            }
        }
        enough
    }

    /// 汇总之后再批一份。
    fn grant(&mut self, node: usize, demand: Power) -> bool {
        self.trail.clear();
        let (mut at, mut less) = (node, demand as i64);
        loop {
            let b = &self.branches[at];
            let before = self.spare[at];
            let after = before - less;
            self.spare[at] = after;
            self.trail.push((at as u32, less));
            if after < -b.capacity {
                for &(at, less) in self.trail.iter() {
                    self.spare[at as usize] += less;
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
    /// 折叠树每个节点上此刻的供给之和。大到可能溢出时返回 `None`。
    pub(in crate::scheduled) fn supply(&self, input: &AllocInput) -> Option<Vec<i64>> {
        let mut supply = vec![0i64; self.compact.branches.len()];
        let mut total: Power = 0;
        for &terminal in &self.order {
            let (port, left) = terminal.offer(input);
            total = total.checked_add(left).filter(|&t| t <= MAX_TOTAL)?;
            supply[self.place(port.node)] += left as i64;
        }
        Some(supply)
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
    ) -> Option<Vec<LoadResult>> {
        let branches = self.compact.branches.as_slice();
        let GrantsScratch {
            spare,
            trail,
            ports,
            short,
            served,
            headroom,
        } = scratch;
        spare.clear();
        spare.extend_from_slice(supply);
        trail.clear();
        ports.reset(branches.len());
        short.clear();
        served.clear();
        served.resize(branches.len(), 0);
        let mut results = Vec::with_capacity(loads.len());
        let mut held: Power = 0;
        let mut use_headroom = false;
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
                if self.deep {
                    headroom.reset(self.chains(), branches, spare);
                    use_headroom = true;
                }
            }
            let status = topo.load_status(load);
            let wait = if status != TermStatus::Ok {
                Wait::Status(status)
            } else {
                let node = self.place(load.port.node);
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
                            spare,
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
                        spare[node] -= load.demand as i64;
                    }
                    *left -= load.demand;
                    served[node] += load.demand as i64;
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
            let mut surplus = Surplus {
                branches,
                spare,
                trail,
            };
            if !surplus.gather() {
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
