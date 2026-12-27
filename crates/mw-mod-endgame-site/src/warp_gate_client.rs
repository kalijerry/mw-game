//! 跃迁门电网客户端与共享状态：自动吸取分段与星核燃料、向五档以上电网申请充能功率并幂等触发通关。

use crate::warp_gate_cargo::WarpGateIds;
use mw_endgame::endgame_cls_reward::Medals;
use mw_endgame::warp_gate::commission::{Commission, SECTORS};
use mw_endgame::warp_gate::{WarpGateSaved, WarpGateState, WARP_POWER_TIER};
use mw_machine::Machine;
use mw_power::{build_topology, Grid, LoadReq, Port, Power, PowerClient};
use mw_world::BlockPos;
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock, Weak};

pub(crate) struct Row {
    pub state: WarpGateState,
    pub machine: Option<Weak<RwLock<Machine>>>,
    pub index: Option<usize>,
    pub port: Option<Port>,
    pub grid_tier: u8,
    /// 上一次求解有没有拿足电，管到下一次求解为止。
    pub powered: bool,
    /// 门下有没有场缓冲器。
    pub buffered: bool,
    pub last_ms: u64,
}

impl Row {
    pub fn new(now_ms: u64) -> Self {
        Self {
            state: WarpGateState::new(),
            machine: None,
            index: None,
            port: None,
            grid_tier: 0,
            powered: false,
            buffered: false,
            last_ms: now_ms,
        }
    }

    /// 把上一次求解以来的时间走完，供没供足电按 [`Row::powered`]。
    pub fn elapse(&mut self, now_ms: u64) {
        let mut left = now_ms.saturating_sub(self.last_ms);
        self.last_ms = self.last_ms.max(now_ms);
        while left > 0 {
            left = self
                .state
                .advance(now_ms - left, left, self.powered, self.buffered);
            // 换步后功率变了，要等下一次求解；`next_event_ms` 正好停在换步那一刻。
            if self.powered {
                break;
            }
        }
    }

    pub fn pull_inputs(&mut self, ids: &WarpGateIds) {
        let Some(m) = self.machine.as_ref().and_then(Weak::upgrade) else {
            return;
        };
        let mut m = m.write().unwrap_or_else(|e| e.into_inner());
        ids.exchange(&mut self.state, &mut m);
    }
}

/// 跃迁门工程上次取走以来的进展，给任务书记账。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WarpMilestones {
    /// 吊上去的分段数。
    pub hoisted: u32,
    /// 验收过的分段数。
    pub checked: u32,
    /// 试点火成功次数。
    pub trials: u32,
    /// 十二扇区全部校准完的次数。
    pub calibrated: u32,
    /// 点亮次数。
    pub ignitions: u32,
    /// 远航回港趟数。
    pub voyages: u32,
}

impl WarpMilestones {
    fn snapshot(state: &WarpGateState) -> (Commission, bool, u32) {
        let done = state.voyage().done;
        (*state.commission(), state.is_activated(), done)
    }

    fn add(&mut self, before: (Commission, bool, u32), state: &WarpGateState) {
        let (old, lit, done) = before;
        let new = state.commission();
        self.hoisted += (new.hoisted & !old.hoisted).count_ones();
        self.checked += (new.checked & !old.checked).count_ones();
        self.trials += u32::from(new.trial && !old.trial);
        self.calibrated += u32::from(new.sector == SECTORS && old.sector < SECTORS);
        self.ignitions += u32::from(state.is_activated() && !lit);
        self.voyages += state.voyage().done.saturating_sub(done);
    }
}

#[derive(Default)]
pub(crate) struct Shared {
    pub rows: BTreeMap<BlockPos, Row>,
    pub pending: BTreeMap<BlockPos, WarpGateSaved>,
    pub medals: Medals,
    pub victory: Option<(BlockPos, u64)>,
    pub emitted: bool,
    /// 还没被宿主取走的工程进展；不存档。
    pub milestones: WarpMilestones,
}

#[derive(Clone, Default)]
pub(crate) struct Client {
    pub shared: Arc<RwLock<Shared>>,
    pub ids: Arc<WarpGateIds>,
}

impl Shared {
    /// 走完各门的时间，有门激活就发勋章、记通关。
    pub fn elapse(&mut self, now_ms: u64) {
        for (&pos, row) in &mut self.rows {
            let before = WarpMilestones::snapshot(&row.state);
            row.elapse(now_ms);
            self.milestones.add(before, &row.state);
            self.medals.observe_warp_gate(&row.state);
            if let (None, Some(at)) = (self.victory, row.state.activated_at_ms()) {
                self.victory = Some((pos, at));
            }
        }
    }
}

impl PowerClient for Client {
    fn refuel(&mut self, grid: &mut Grid, now_ms: u64) {
        let mut st = self.shared.write().unwrap_or_else(|e| e.into_inner());
        if st.rows.is_empty() {
            return;
        }
        st.elapse(now_ms);
        let topo = build_topology(grid.spec());
        for row in st.rows.values_mut() {
            row.port = row.index.map(|i| grid.spec().stores[i].port);
            row.grid_tier = row
                .port
                .and_then(|p| topo.segment_of.get(p.node))
                .and_then(|&seg| topo.segment_tier[seg])
                .unwrap_or(0);
            row.pull_inputs(&self.ids);
        }
    }

    fn requests(&self, _now_ms: u64) -> Vec<LoadReq> {
        let st = self.shared.read().unwrap_or_else(|e| e.into_inner());
        st.rows
            .values()
            .enumerate()
            .filter_map(|(id, row)| {
                let port = row.port?;
                let demand = row.state.power_demand(row.grid_tier);
                (demand > 0).then_some(LoadReq {
                    id,
                    port,
                    min_tier: WARP_POWER_TIER,
                    demand,
                })
            })
            .collect()
    }

    fn next_event_ms(&self, now_ms: u64) -> Option<u64> {
        let st = self.shared.read().unwrap_or_else(|e| e.into_inner());
        st.rows
            .values()
            .filter(|r| r.state.step().is_some() || r.state.is_activated())
            .map(|r| {
                // 等料、等电时每个整秒看一次；其余还要停在换步和退步的那一刻。
                let second = (now_ms / 1_000 + 1) * 1_000;
                let change = r.state.next_change_ms(r.powered, r.buffered);
                change.map_or(second, |ms| second.min(now_ms + ms))
            })
            .min()
    }

    fn step(&mut self, _now_ms: u64, granted: &[Power]) {
        let mut st = self.shared.write().unwrap_or_else(|e| e.into_inner());
        let mut grants = granted.iter().copied();
        for row in st.rows.values_mut() {
            let demand = row
                .port
                .map_or(0, |_| row.state.power_demand(row.grid_tier));
            row.powered = demand > 0 && grants.next().unwrap_or(0) >= demand;
        }
    }
}
