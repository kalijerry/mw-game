//! 热线的电网客户端：先走完上次供电管着的时间，再为在做事的设备要电。

use crate::ids::HotIds;
use crate::row::{Row, HOT_POWER_TIER};
use crate::shared::{key, Shared};
use mw_power::{build_topology, Grid, LoadReq, Power, PowerClient};
use mw_world::BlockPos;
use std::sync::{Arc, RwLock};

#[derive(Clone)]
pub(crate) struct Client {
    pub shared: Arc<RwLock<Shared>>,
    pub ids: HotIds,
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
        let asks = shared.rows.iter().enumerate();
        asks.filter_map(|(id, (&p, row))| {
            let demand = self.ask(&shared, p, row);
            (demand > 0).then_some(LoadReq {
                id,
                port: row.port?,
                min_tier: HOT_POWER_TIER,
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
        let asks: Vec<_> = (shared.rows.iter())
            .map(|(&p, row)| (p, row.port.map_or(0, |_| self.ask(&shared, p, row))))
            .collect();
        let mut granted = granted.iter().copied();
        for (p, asked) in asks {
            let got = if asked > 0 {
                granted.next().unwrap_or(0)
            } else {
                0
            };
            if let Some(row) = shared.rows.get_mut(&p) {
                row.powered = asked > 0 && row.grid_tier >= HOT_POWER_TIER && got >= asked;
            }
        }
    }
}

impl Client {
    fn ask(&self, shared: &Shared, p: BlockPos, row: &Row) -> Power {
        let cell = shared.line.cells.get(&key(p));
        cell.map_or(0, |c| row.request(c, shared.blocked(p), &self.ids))
    }
}
