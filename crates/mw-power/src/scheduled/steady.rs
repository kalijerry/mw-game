//! 先判定谁有电，再一次算出全网流量；名单没变就沿用上次的流量。
//!
//! 每批完工都会把这台设备的申请挪到队尾。先后决定不够分时谁停电，但名单定下之后，
//! 每台电源出多少、每条电缆走多少也就定了，与先后无关。所以这里先快速判定名单，
//! 名单和供给都没变时直接沿用上次的流量，不必为换了先后的同一组申请重算整张电网。
//!
//! 停电原因例外：完整求解报的是轮到它时的瓶颈，这里报的是名单上的都分完之后的瓶颈，
//! 才不随先后变。结果不取决于上次算过什么，读档或换推进步长都一样。

use super::tree::{GrantsScratch, ServedScratch, Tree};
use super::ScheduledFlow;
use crate::solve::Partition;
use crate::{
    Allocation, Allocator, Grid, LoadReq, LoadResult, PageExecutor, Power, TermStatus, Wait,
};
use std::sync::Weak;

/// 电源少的电网重算很便宜，照旧整张求解。
const MIN_SOURCES: usize = 64;

/// 单张电网的分电入口。除停电原因外，结果与 [`ScheduledFlow`] 逐项相同。
#[derive(Default)]
pub struct SteadyFlow {
    plan: ScheduledFlow,
    layout: Weak<()>,
    /// 这张电网能不能先判名单。
    split: bool,
    source: Weak<()>,
    /// 电网此刻的供给，按端口上限截断：油箱和电池只要还够满功率，存量变化就不算变。
    supply: Vec<(Power, Power)>,
    supply_scratch: Vec<(Power, Power)>,
    /// 折叠树每个节点上的供给之和。
    offered: Vec<i64>,
    /// 上次没分到电的节点。只用来猜从哪一项起要逐项判定，猜错只会慢，不会错。
    lost: Vec<bool>,
    scratch: GrantsScratch,
    served_scratch: ServedScratch,
    asked_scratch: Vec<usize>,
    results_scratch: Vec<LoadResult>,
    last: Option<Last>,
    whole: Option<Whole>,
}

/// 判不了名单的电网（电缆成环、单向阀等）上一次的结果与分区记录。
#[derive(Default)]
struct Whole {
    partition: Option<Box<Partition>>,
    layout: Weak<()>,
    supply: Vec<(Power, Power)>,
    loads: Vec<LoadReq>,
    flows: Allocation,
}

struct Last {
    served: Vec<i64>,
    flows: Allocation,
    /// 在哪个节点申请会因为什么供不上（按节点号排序）。供不上时那里能拿到的电都已试过，与要多少无关。
    reasons: Vec<(usize, Wait)>,
}

impl Last {
    fn reason(&self, node: usize) -> Option<Wait> {
        let idx = self.reasons.binary_search_by_key(&node, |&(n, _)| n).ok()?;
        Some(self.reasons[idx].1)
    }
}

impl SteadyFlow {
    /// 分一次电。`loads` 按先后排列，前面的先得。
    /// 同一个实例须一直传同一种 `allocator`：沿用上次结果时不再问它。
    pub fn allocate(
        &mut self,
        grid: &Grid,
        allocator: &dyn Allocator,
        loads: &[LoadReq],
        pool: &impl PageExecutor,
    ) -> Allocation {
        // 没有申请也要算：光伏给电池充电时，每台电池都可能要问遍全部电源。
        if allocator.supports_scheduled_flow() && allocator.supports_ranked_trees() {
            if let Some(out) = self.settle(grid, loads, pool) {
                return out;
            }
            if grid.spec().sources.len() >= MIN_SOURCES && self.plan.tree(grid).is_none() {
                return self.whole(grid, allocator, loads, pool);
            }
        }
        self.plan.allocate(grid, allocator, loads, pool)
    }

    /// 求解只看截断后的供给，所以电池存量一直在变、但都还够满功率时，答案逐项不变。
    /// 整片铺开的电缆算一次很贵，这时直接沿用。
    fn whole(
        &mut self,
        grid: &Grid,
        allocator: &dyn Allocator,
        loads: &[LoadReq],
        pool: &impl PageExecutor,
    ) -> Allocation {
        let layout = grid.layout_token();
        fill_supply(grid, &mut self.supply_scratch);
        // 分区记录里的申请下标只对应同时生成的快照。切换求解方式时整份作废。
        let partitioned = allocator.supports_component_windows() && !grid.spec().links.is_empty();
        if self
            .whole
            .as_ref()
            .is_some_and(|w| !w.layout.ptr_eq(&layout) || w.partition.is_some() != partitioned)
        {
            self.whole = None;
        }
        if let Some(last) = &self.whole {
            if last.supply == self.supply_scratch && last.loads == loads {
                return last.flows.clone();
            }
        }
        let mut whole = self.whole.take().unwrap_or_default();
        let flows = if partitioned {
            let partition = whole
                .partition
                .get_or_insert_with(|| Box::new(Partition::new(grid)));
            partition.allocate(
                &grid.allocation_input(loads),
                &whole.loads,
                &whole.supply,
                &self.supply_scratch,
                &whole.flows,
            )
        } else {
            self.plan.allocate(grid, allocator, loads, pool)
        };
        whole.layout = layout;
        std::mem::swap(&mut whole.supply, &mut self.supply_scratch);
        whole.loads.clear();
        whole.loads.extend_from_slice(loads);
        whole.flows = flows.clone();
        self.whole = Some(whole);
        flows
    }

    fn settle(
        &mut self,
        grid: &Grid,
        loads: &[LoadReq],
        pool: &impl PageExecutor,
    ) -> Option<Allocation> {
        let layout = grid.layout_token();
        let stale = !self.layout.ptr_eq(&layout);
        let tree = self.plan.tree(grid);
        if stale {
            self.layout = layout;
            self.split = tree.as_ref().is_some_and(|t| t.forks()) && splits(grid);
        }
        let tree = tree.filter(|_| self.split)?;
        let stale = stale | tree.fold(loads, grid.spec().links.len());
        let source = grid.supply_token();
        if stale || !self.source.ptr_eq(&source) {
            fill_supply(grid, &mut self.supply_scratch);
            if stale || self.supply_scratch != self.supply {
                self.last = None;
                self.source = Weak::new();
                self.supply.clear();
                tree.fill_supply(&grid.allocation_input(&[]), &mut self.offered)?;
                std::mem::swap(&mut self.supply, &mut self.supply_scratch);
            }
            self.source = source;
        }
        let topo = grid.topology();
        let lost = |load: &LoadReq| self.lost.get(load.port.node) == Some(&true);
        let sure = loads.iter().position(lost).unwrap_or(loads.len());
        let mut granted_loads = std::mem::take(&mut self.results_scratch);
        if tree
            .grants(
                topo,
                loads,
                &self.offered,
                sure,
                &mut self.scratch,
                &mut granted_loads,
                pool,
            )
            .is_none()
            && tree
                .grants(
                    topo,
                    loads,
                    &self.offered,
                    0,
                    &mut self.scratch,
                    &mut granted_loads,
                    pool,
                )
                .is_none()
        {
            self.results_scratch = granted_loads;
            return None;
        }
        let known = self.last.as_ref().is_some_and(|last| {
            let known = |&i: &usize| last.reason(loads[i].port.node).is_some();
            last.served == self.scratch.served && self.scratch.short.iter().all(known)
        });
        if !known {
            let prev = self.last.take();
            let solved = Last::solve(
                tree,
                grid,
                loads,
                &mut self.scratch,
                &mut self.served_scratch,
                &mut self.asked_scratch,
                prev,
                pool,
            );
            let Some(solved) = solved else {
                self.results_scratch = granted_loads;
                return None;
            };
            self.last = Some(solved);
            self.lost.clear();
            self.lost.resize(grid.spec().nodes, false);
            for &i in &self.scratch.short {
                self.lost[loads[i].port.node] = true;
            }
        }
        let Some(last) = self.last.as_ref() else {
            self.results_scratch = granted_loads;
            return None;
        };
        for &i in &self.scratch.short {
            granted_loads[i].wait = last.reason(loads[i].port.node).expect("solved");
        }
        Some(Allocation {
            loads: granted_loads,
            ..last.flows.clone()
        })
    }
}

impl Last {
    #[allow(clippy::too_many_arguments)]
    fn solve(
        tree: &mut Tree,
        grid: &Grid,
        loads: &[LoadReq],
        scratch: &mut GrantsScratch,
        served_scratch: &mut ServedScratch,
        asked: &mut Vec<usize>,
        prev: Option<Self>,
        pool: &impl PageExecutor,
    ) -> Option<Self> {
        let (old_served, mut flows, mut reasons) = match prev {
            Some(p) => (p.served, p.flows, p.reasons),
            None => (Vec::new(), Allocation::default(), Vec::new()),
        };
        asked.clear();
        asked.extend(scratch.short.iter().map(|&i| loads[i].port.node));
        asked.sort_unstable();
        asked.dedup();
        // 把上一轮 `last.served` 和 `last.flows` 的底层内存换回复用，避免每轮重新分配。
        let served = std::mem::replace(&mut scratch.served, old_served);
        let waits = tree.solve_served(
            &grid.allocation_input(&[]),
            &served,
            asked,
            served_scratch,
            &mut flows,
            pool,
        )?;
        reasons.clear();
        reasons.extend(asked.iter().copied().zip(waits));
        Some(Self {
            served,
            flows,
            reasons,
        })
    }
}

/// 各电源此刻能出多少；各储能此刻能放多少、还能收多少。
fn fill_supply(grid: &Grid, out: &mut Vec<(Power, Power)>) {
    out.clear();
    let spec = grid.spec();
    out.reserve((spec.sources.len() + spec.stores.len()).saturating_sub(out.capacity()));
    for (i, s) in spec.sources.iter().enumerate() {
        let most = s.max_output.min(s.port.capacity());
        out.push((grid.source_available(i).min(most), 0));
    }
    for (i, s) in spec.stores.iter().enumerate() {
        let (held, most) = (grid.stored(i), s.port.capacity());
        out.push((held.min(most), (s.capacity - held).min(most)));
    }
}

/// 只数还接着的电源和储能：拆掉的只留编号，重开存档后就没有了，不能影响走哪条规则。
/// 多端口储能的几个口共用限额，名单要靠完整求解。
fn splits(grid: &Grid) -> bool {
    let (spec, topo) = (grid.spec(), grid.topology());
    let live = topo.source_status.iter();
    live.filter(|&&s| s == TermStatus::Ok).count() >= MIN_SOURCES
        && !(spec.stores.iter().zip(&topo.store_status))
            .any(|(s, &status)| s.shared.is_some() && status == TermStatus::Ok)
}
