//! 跃迁门电网客户端与共享状态：自动吸取分段与星核燃料、向五档以上电网申请充能功率并幂等触发通关。

use mw_endgame::endgame_cls_reward::Medals;
use mw_endgame::warp_gate::{
    WarpGateSaved, WarpGateState, WarpSegment, WARP_CHARGE_MS, WARP_POWER_TIER,
};
use mw_machine::Machine;
use mw_power::{build_topology, Grid, LoadReq, Port, Power, PowerClient};
use mw_world::BlockPos;
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock, Weak};

/// 跃迁门用到的宿主物品编号。
#[derive(Clone, Copy, Debug, Default)]
pub struct WarpGateIds {
    /// 与 [`WarpSegment::ALL`] 同序的 4 个分段物品编号。
    pub segments: [Option<u32>; 4],
    /// 星核燃料物品编号。
    pub fuel: Option<u32>,
}

impl WarpGateIds {
    /// 把稳定键名解析为宿主物品编号。
    pub fn resolve(item: impl Fn(&str) -> Option<u32>) -> Self {
        Self {
            segments: WarpSegment::ALL.map(|s| item(s.item_key())),
            fuel: item("star_core_fuel"),
        }
    }
}

pub(crate) struct Row {
    pub state: WarpGateState,
    pub machine: Option<Weak<RwLock<Machine>>>,
    pub index: Option<usize>,
    pub port: Option<Port>,
    pub grid_tier: u8,
    pub powered: bool,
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
            last_ms: now_ms,
        }
    }

    pub fn pull_inputs(&mut self, ids: &WarpGateIds) {
        if self.state.is_activated() {
            return;
        }
        let Some(m) = self.machine.as_ref().and_then(Weak::upgrade) else {
            return;
        };
        let mut m = m.write().unwrap_or_else(|e| e.into_inner());
        for (idx, seg) in WarpSegment::ALL.into_iter().enumerate() {
            if self.state.has_segment(seg) {
                continue;
            }
            if let Some(id) = ids.segments[idx] {
                if m.input.extract(id, 1) == 1 {
                    self.state.install_segment(seg);
                }
            }
        }
        if let Some(fuel_id) = ids.fuel {
            let have = m.input.count(fuel_id);
            if have > 0 && m.input.extract(fuel_id, have) == have {
                self.state.add_fuel(u64::from(have));
            }
        }
    }
}

#[derive(Default)]
pub(crate) struct Shared {
    pub rows: BTreeMap<BlockPos, Row>,
    pub pending: BTreeMap<BlockPos, WarpGateSaved>,
    pub medals: Medals,
    pub victory: Option<(BlockPos, u64)>,
    pub emitted: bool,
}

#[derive(Clone, Default)]
pub(crate) struct Client {
    pub shared: Arc<RwLock<Shared>>,
    pub ids: Arc<WarpGateIds>,
}

impl Shared {
    fn step_row_victory(&mut self, pos: BlockPos, at_ms: u64) {
        if let Some(row) = self.rows.get(&pos) {
            self.medals.observe_warp_gate(&row.state);
        }
        if self.victory.is_none() {
            self.victory = Some((pos, at_ms));
        }
    }
}

impl PowerClient for Client {
    fn refuel(&mut self, grid: &mut Grid, now_ms: u64) {
        let mut st = self.shared.write().unwrap_or_else(|e| e.into_inner());
        if st.rows.is_empty() {
            return;
        }
        let topo = build_topology(grid.spec());
        let mut newly = None;
        for (&pos, row) in st.rows.iter_mut() {
            row.port = row.index.map(|i| grid.spec().stores[i].port);
            row.grid_tier = row
                .port
                .and_then(|p| topo.segment_of.get(p.node))
                .and_then(|&seg| topo.segment_tier[seg])
                .unwrap_or(0);
            row.pull_inputs(&self.ids);
            let dt = now_ms.saturating_sub(row.last_ms);
            row.last_ms = row.last_ms.max(now_ms);
            if row.state.advance(now_ms, dt, row.grid_tier, row.powered) && newly.is_none() {
                newly = Some((pos, now_ms));
            }
        }
        if let Some((pos, at_ms)) = newly {
            st.step_row_victory(pos, at_ms);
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
            .filter(|r| !r.state.is_activated() && r.state.power_demand(r.grid_tier) > 0)
            .map(|r| {
                let left = WARP_CHARGE_MS.saturating_sub(r.state.charge_ms());
                now_ms.saturating_add(left.clamp(1, 1_000))
            })
            .min()
    }

    fn step(&mut self, now_ms: u64, granted: &[Power]) {
        let mut st = self.shared.write().unwrap_or_else(|e| e.into_inner());
        let mut grants = granted.iter().copied();
        let mut newly = None;
        for (&pos, row) in st.rows.iter_mut() {
            let demand = row
                .port
                .map_or(0, |_| row.state.power_demand(row.grid_tier));
            let got = if demand > 0 {
                grants.next().unwrap_or(0)
            } else {
                0
            };
            row.powered = demand > 0 && got >= demand;
            let dt = now_ms.saturating_sub(row.last_ms);
            row.last_ms = row.last_ms.max(now_ms);
            if row.state.advance(now_ms, dt, row.grid_tier, row.powered) && newly.is_none() {
                newly = Some((pos, now_ms));
            }
        }
        if let Some((pos, at_ms)) = newly {
            st.step_row_victory(pos, at_ms);
        }
    }
}
