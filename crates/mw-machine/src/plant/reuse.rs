//! Reuse the electrical decision only. Every client and machine still sees the event.
use super::Plant;
use mw_power::{Allocation, Allocator, Grid, LoadReq, PageExecutor, SteadyFlow};
use std::sync::{Arc, Weak};

#[derive(Default)]
pub(super) struct Decision {
    layout: Weak<()>,
    supply: Weak<()>,
    loads: Vec<LoadReq>,
    result: Arc<Allocation>,
    plan: SteadyFlow,
    all_granted_invariant: bool,
}

impl Plant {
    /// 不复用排线方案的完整求解，测试里当对照。
    #[cfg(test)]
    pub(super) fn dispatch(&mut self, loads: &[LoadReq]) -> Arc<Allocation> {
        self.cached(loads, |grid, allocator, _| {
            (allocator.allocate(&grid.allocation_input(loads)), false)
        })
    }

    // 调用方已核实所有申请页没有变化，且本轮没有额外负载。
    pub(super) fn unchanged_dispatch(&self) -> bool {
        self.previous.as_ref().is_some_and(|last| {
            Arc::ptr_eq(&self.flows, &last.result)
                && last.layout.ptr_eq(&self.grid.layout_token())
                && last.supply.ptr_eq(&self.grid.supply_token())
        })
    }

    /// 最近一次缓存分配是否为“森林全获批且无端口容量冲突”，换序不改变结果与流量。
    pub(super) fn last_all_granted_invariant(&self) -> bool {
        self.previous
            .as_ref()
            .is_some_and(|last| last.all_granted_invariant && self.unchanged_dispatch())
    }

    /// 在已证明“森林中全部有效申请获批且仅将已批开工移入在制”时，原位更新 `loads` 顺序并复用流量。
    pub(super) fn replace_granted_loads(&mut self, loads: &[LoadReq]) {
        let Some(last) = self.previous.as_mut() else {
            return;
        };
        let topo = self.grid.topology();
        let fill = |out: &mut Vec<mw_power::LoadResult>| {
            out.clear();
            out.extend(loads.iter().enumerate().map(|(id, req)| {
                let status = topo.load_status(req);
                if status == mw_power::TermStatus::Ok {
                    mw_power::LoadResult {
                        id,
                        granted: req.demand,
                        wait: mw_power::Wait::None,
                    }
                } else {
                    mw_power::LoadResult {
                        id,
                        granted: 0,
                        wait: mw_power::Wait::Status(status),
                    }
                }
            }));
        };
        if Arc::ptr_eq(&self.flows, &last.result) && Arc::strong_count(&self.flows) == 2 {
            last.result = Arc::default();
            fill(&mut Arc::make_mut(&mut self.flows).loads);
            last.result = self.flows.clone();
        } else {
            let mut next = (*self.flows).clone();
            fill(&mut next.loads);
            let result = Arc::new(next);
            self.flows = result.clone();
            last.result = result;
        }
        last.loads.clear();
        last.loads.extend_from_slice(loads);
    }

    pub(super) fn dispatch_scheduled(
        &mut self,
        loads: &[LoadReq],
        pool: &impl PageExecutor,
    ) -> Arc<Allocation> {
        self.cached(loads, |grid, allocator, plan| {
            let out = plan.allocate(grid, allocator, loads, pool);
            (out, plan.all_granted_invariant())
        })
    }

    fn cached(
        &mut self,
        loads: &[LoadReq],
        allocate: impl FnOnce(&Grid, &dyn Allocator, &mut SteadyFlow) -> (Allocation, bool),
    ) -> Arc<Allocation> {
        if !self.allocator.supports_flow_windows() {
            return Arc::new(self.grid.allocate(self.allocator.as_ref(), loads));
        }
        let layout = self.grid.layout_token();
        let supply = self.grid.supply_token();
        let last = self.previous.get_or_insert_with(Box::default);
        if last.layout.ptr_eq(&layout) && last.supply.ptr_eq(&supply) && last.loads == loads {
            return last.result.clone();
        }
        let (out, invariant) = allocate(&self.grid, self.allocator.as_ref(), &mut last.plan);
        let result = Arc::new(out);
        last.layout = layout;
        last.supply = supply;
        last.all_granted_invariant = invariant;
        last.loads.clear();
        last.loads.extend_from_slice(loads);
        last.result = result.clone();
        result
    }
}

#[cfg(test)]
mod tests;
