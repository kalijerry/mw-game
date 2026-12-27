//! 压机和烧结炉的电网客户端：先走完上次供电管着的时间，再为能开工的那些要电。

use crate::ids::DenseIds;
use crate::row::{Row, Work};
use crate::shared::Shared;
use crate::site::{FURNACE_POWER, POWER_TIER, PRESS_POWER};
use mw_power::{build_topology, Grid, LoadReq, Power, PowerClient};
use std::sync::{Arc, RwLock};

pub(crate) struct Client {
    pub shared: Arc<RwLock<Shared>>,
    pub ids: DenseIds,
}

impl Client {
    fn ask(&self, row: &Row) -> Power {
        if row.port.is_none() || !row.wants_power(&self.ids) {
            return 0;
        }
        match row.work {
            Work::Press { .. } => PRESS_POWER,
            Work::Furnace { .. } => FURNACE_POWER[usize::from(row.field)],
        }
    }
}

impl PowerClient for Client {
    fn refuel(&mut self, grid: &mut Grid, now_ms: u64) {
        let mut shared = self.shared.write().unwrap_or_else(|e| e.into_inner());
        if shared.rows.is_empty() {
            shared.last_s = now_ms / 1_000;
            return;
        }
        shared.elapse(now_ms, &self.ids);
        let topo = build_topology(grid.spec());
        for row in shared.rows.values_mut() {
            row.port = row.index.map(|i| grid.spec().stores[i].port);
            row.grid_tier = row
                .port
                .and_then(|p| topo.segment_of.get(p.node))
                .and_then(|&seg| topo.segment_tier[seg])
                .unwrap_or(0);
            row.deliver();
        }
    }

    fn requests(&self, _now_ms: u64) -> Vec<LoadReq> {
        let shared = self.shared.read().unwrap_or_else(|e| e.into_inner());
        let asks = shared.rows.values().enumerate();
        asks.filter_map(|(id, row)| {
            let demand = self.ask(row);
            (demand > 0).then_some(LoadReq {
                id,
                port: row.port?,
                min_tier: POWER_TIER,
                demand,
            })
        })
        .collect()
    }

    fn next_event_ms(&self, now_ms: u64) -> Option<u64> {
        let shared = self.shared.read().unwrap_or_else(|e| e.into_inner());
        (!shared.rows.is_empty()).then_some((now_ms / 1_000 + 1) * 1_000)
    }

    fn step(&mut self, _now_ms: u64, granted: &[Power]) {
        let mut shared = self.shared.write().unwrap_or_else(|e| e.into_inner());
        let mut granted = granted.iter().copied();
        for row in shared.rows.values_mut() {
            let asked = self.ask(row);
            let got = match asked {
                0 => 0,
                _ => granted.next().unwrap_or(0),
            };
            row.powered = asked > 0 && row.grid_tier >= POWER_TIER && got >= asked;
        }
    }
}
