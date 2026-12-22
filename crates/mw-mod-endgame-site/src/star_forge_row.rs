//! 一台成形恒星熔炉的运转，以及把全部熔炉挂进电网时钟的客户端。
//!
//! 熔炉暂不耗电：挂成客户端只为按游戏时间推进。每个整秒和每批完工时刻结算一次。

use crate::star_forge::{StarForgeIds, StarForgeReading, BATCH_MS, BURN_LEVEL, SMELT_TEMP};
use crate::star_forge_save::{Reader, Writer};
use mw_endgame::star_core::CoreSaved;
use mw_endgame::star_forge::{Bay, Chamber, Forge, Order, Recipe};
use mw_machine::{Factory, Machine};
use mw_power::{Grid, LoadReq, Power, PowerClient};
use mw_world::BlockPos;
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock, Weak};

/// 核心里备到这么多份就不再从燃料口取。
const FUEL_BUFFER: u64 = 200;

#[derive(Default)]
struct Port {
    pos: Option<BlockPos>,
    machine: Option<Weak<RwLock<Machine>>>,
}

impl Port {
    fn with<R>(&self, f: impl FnOnce(&mut Machine) -> R) -> Option<R> {
        let m = self.machine.as_ref()?.upgrade()?;
        let mut m = m.write().unwrap_or_else(|e| e.into_inner());
        Some(f(&mut m))
    }
}

/// 一台成形熔炉。
pub(crate) struct Row {
    forge: Forge,
    /// 每个舱这一轮做的热锭物品。
    making: Vec<u32>,
    /// 已做出、热锭出口还放不下的产物。
    owed: BTreeMap<u32, u64>,
    /// 燃料、入料、热锭三个口。
    ports: [Port; 3],
    last_ms: u64,
}

impl Row {
    pub fn new(now: u64) -> Self {
        Self {
            forge: Forge::new(&[]),
            making: Vec::new(),
            owed: BTreeMap::new(),
            ports: Default::default(),
            last_ms: now,
        }
    }

    pub fn set_ports(&mut self, at: [Option<BlockPos>; 3]) {
        for (port, pos) in self.ports.iter_mut().zip(at) {
            if port.pos != pos {
                *port = Port { pos, machine: None };
            }
        }
    }

    /// 舱数变化：多的补空舱；拆掉的舱里在制的批次作废。
    pub fn set_bays(&mut self, n: usize) {
        self.making.resize(n, 0);
        self.forge.chambers.truncate(n);
        while self.forge.chambers.len() < n {
            self.forge.chambers.push(Chamber {
                bay: Bay::Smelt,
                order: None,
            });
        }
    }

    pub fn relink(&mut self, factory: &Factory) {
        for p in &mut self.ports {
            if p.machine.as_ref().is_some_and(|w| w.strong_count() > 0) {
                continue;
            }
            p.machine = p
                .pos
                .and_then(|pos| factory.machines.machine_at(pos))
                .and_then(|id| factory.plant.machine_handle(id));
        }
    }

    pub fn reading(&self) -> StarForgeReading {
        let orders = self.forge.chambers.iter().filter_map(|c| c.order.as_ref());
        StarForgeReading {
            lit: self.forge.core.lit(),
            fuel: self.forge.core.stock(),
            bays: self.forge.chambers.len(),
            running: orders.map(|o| o.running.len() as u64).sum(),
            batches: self.forge.core.batches(),
        }
    }

    /// 走到 `now`：烧燃料与批次、收热锭、补燃料、点火、给空舱下料。
    pub fn service(&mut self, now: u64, ids: &StarForgeIds) {
        let dt = now.saturating_sub(self.last_ms);
        self.last_ms = now;
        self.forge.advance(u32::try_from(dt).unwrap_or(u32::MAX));
        for (c, &item) in self.forge.chambers.iter_mut().zip(&self.making) {
            if let Some(o) = c.order.as_mut().filter(|o| o.done > 0) {
                *self.owed.entry(item).or_default() += u64::from(o.done);
                o.done = 0;
            }
        }
        let owed = &mut self.owed;
        self.ports[2].with(|m| {
            owed.retain(|&item, n| {
                let put = m.output.insert(item, u32::try_from(*n).unwrap_or(u32::MAX));
                *n -= u64::from(put);
                *n > 0
            });
        });
        self.refuel_core(ids);
        self.start(ids);
    }

    fn refuel_core(&mut self, ids: &StarForgeIds) {
        let stock = self.forge.core.stock();
        let Some(fuel) = ids.fuel.filter(|_| stock < FUEL_BUFFER) else {
            return;
        };
        let want = (FUEL_BUFFER - stock) as u32;
        if let Some(got) = self.ports[0].with(|m| m.input.extract(fuel, want)) {
            self.forge.core.feed(u64::from(got));
        }
    }

    fn start(&mut self, ids: &StarForgeIds) {
        let idle = |o: &Option<Order>| {
            o.as_ref()
                .is_none_or(|o| o.waiting == 0 && o.running.is_empty())
        };
        if !self.owed.is_empty() || !self.forge.chambers.iter().any(|c| idle(&c.order)) {
            return;
        }
        let ore = self.ports[1].with(|m| {
            let items = m.input.items();
            items
                .into_iter()
                .any(|(item, _)| ids.smelt.iter().any(|&(o, _)| o == item))
        });
        if ore != Some(true) {
            return;
        }
        if !self.forge.core.lit()
            && self
                .forge
                .core
                .ignite(BURN_LEVEL, &self.forge.perks)
                .is_err()
        {
            return;
        }
        let recipe = Recipe {
            temp: SMELT_TEMP,
            time_ms: BATCH_MS,
        };
        for i in 0..self.forge.chambers.len() {
            if !idle(&self.forge.chambers[i].order) {
                continue;
            }
            let cap = Bay::Smelt.parallel(self.forge.core.level(), &self.forge.perks);
            let taken = self.ports[1].with(|m| {
                ids.smelt.iter().find_map(|&(ore, hot)| {
                    let n = m.input.extract(ore, cap);
                    (n > 0).then_some((n, hot))
                })
            });
            if let Some(Some((n, hot))) = taken {
                self.making[i] = hot;
                self.forge.order(i, n, recipe);
            }
        }
    }

    /// 下一次要结算的时刻：最早完工的批次，或下一个整秒。
    fn next_ms(&self) -> u64 {
        let tick = (self.last_ms / 1000 + 1) * 1000;
        let orders = self.forge.chambers.iter().filter_map(|c| c.order.as_ref());
        orders
            .flat_map(|o| o.running.iter())
            .map(|&left| self.last_ms + u64::from(left))
            .fold(tick, u64::min)
    }

    pub fn snapshot(&self) -> Vec<u8> {
        let mut w = Writer::default();
        let core = self.forge.core.save();
        w.u64(u64::from(core.lit));
        w.u64(u64::from(core.level));
        for v in [core.stock, core.acc, core.burned, core.batches] {
            w.u64(v);
        }
        w.u64(self.forge.chambers.len() as u64);
        for (c, &item) in self.forge.chambers.iter().zip(&self.making) {
            w.u64(u64::from(item));
            let order = c.order.as_ref();
            w.u64(order.map_or(0, |o| u64::from(o.waiting)));
            w.u64(order.map_or(0, |o| o.running.len() as u64));
            for &left in order.iter().flat_map(|o| &o.running) {
                w.u64(u64::from(left));
            }
        }
        w.u64(self.owed.len() as u64);
        for (&item, &n) in &self.owed {
            w.u64(u64::from(item));
            w.u64(n);
        }
        w.0
    }

    /// 读回 [`Self::snapshot`]。失败时本台保持原样。
    pub fn restore(&mut self, bytes: &[u8]) -> Result<(), String> {
        let mut r = Reader(bytes);
        let core = CoreSaved {
            lit: r.u64()? != 0,
            level: r.u64()? as u8,
            stock: r.u64()?,
            acc: r.u64()?,
            burned: r.u64()?,
            batches: r.u64()?,
        };
        let mut chambers = Vec::new();
        let mut making = Vec::new();
        for _ in 0..r.u64()? {
            making.push(r.u64()? as u32);
            let waiting = r.u64()? as u32;
            let mut running = Vec::new();
            for _ in 0..r.u64()? {
                running.push(r.u64()? as u32);
            }
            let recipe = Recipe {
                temp: SMELT_TEMP,
                time_ms: BATCH_MS,
            };
            chambers.push(Chamber {
                bay: Bay::Smelt,
                order: Some(Order {
                    recipe,
                    waiting,
                    running,
                    done: 0,
                }),
            });
        }
        let mut owed = BTreeMap::new();
        for _ in 0..r.u64()? {
            owed.insert(r.u64()? as u32, r.u64()?);
        }
        self.forge.core.load(core);
        self.forge.chambers = chambers;
        self.making = making;
        self.owed = owed;
        Ok(())
    }
}

/// 全部恒星熔炉，宿主与电网客户端共用；按控制器位置排。
#[derive(Clone, Default)]
pub(crate) struct Forges {
    pub rows: Arc<RwLock<BTreeMap<BlockPos, Row>>>,
    pub ids: Arc<StarForgeIds>,
}

impl PowerClient for Forges {
    fn refuel(&mut self, _grid: &mut Grid, now_ms: u64) {
        let mut rows = self.rows.write().unwrap_or_else(|e| e.into_inner());
        rows.values_mut()
            .for_each(|row| row.service(now_ms, &self.ids));
    }

    fn requests(&self, _now_ms: u64) -> Vec<LoadReq> {
        Vec::new()
    }

    fn next_event_ms(&self, now_ms: u64) -> Option<u64> {
        let rows = self.rows.read().unwrap_or_else(|e| e.into_inner());
        rows.values().map(|r| r.next_ms().max(now_ms + 1)).min()
    }

    fn step(&mut self, now_ms: u64, _granted: &[Power]) {
        let mut rows = self.rows.write().unwrap_or_else(|e| e.into_inner());
        rows.values_mut()
            .for_each(|row| row.service(now_ms, &self.ids));
    }
}
