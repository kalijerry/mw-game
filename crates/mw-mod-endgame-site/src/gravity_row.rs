//! 单台引力压机：从方块自己的机器里取料、装环、放产物，向五档以上电网要逐段升高的功率。

use mw_endgame::gravity::{strength, Field, Grade, Outcome, Phase, Press, ANCHOR_PAIRS};
use mw_machine::Machine;
use mw_power::{build_topology, Grid, LoadReq, Port, Power, PowerClient};
use mw_world::BlockPos;
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock, Weak};

/// 引力压机要接的最低电网档位。
pub const GRAVITY_POWER_TIER: u8 = 5;
/// 每一级的约束环，与 [`Grade::ALL`] 同序。
pub const GRAVITY_RINGS: [&str; 3] = [
    "confinement_ring",
    "confinement_ring_t2",
    "confinement_ring_t3",
];
/// 每一级的配料与产物，与 [`Grade::ALL`] 同序；数量暂定。
pub const GRAVITY_CHARGES: [GravityCharge; 3] = [
    (&[("compressed_ash", 4)], "degenerate_matter"),
    (
        &[("degenerate_matter", 2), ("stellar_particle", 1)],
        "degenerate_matter_t2",
    ),
    (
        &[("degenerate_matter_t2", 2), ("star_core_fuel", 4)],
        "degenerate_matter_t3",
    ),
];
/// `(配料, 产物)`，一批出一份。
pub type GravityCharge = (&'static [(&'static str, u32)], &'static str);

struct Resolved {
    ring: u32,
    inputs: Vec<(u32, u32)>,
    output: u32,
}

/// 压机用到的宿主物品编号；缺任何一样的等级不开工。
#[derive(Default)]
pub struct GravityIds([Option<Resolved>; 3]);

impl GravityIds {
    /// 把稳定键名解析为宿主物品编号。
    pub fn resolve(item: impl Fn(&str) -> Option<u32>) -> Self {
        Self(std::array::from_fn(|i| {
            let (inputs, output) = GRAVITY_CHARGES[i];
            let inputs: Option<Vec<_>> = inputs.iter().map(|&(k, n)| Some((item(k)?, n))).collect();
            Some(Resolved {
                ring: item(GRAVITY_RINGS[i])?,
                inputs: inputs?,
                output: item(output)?,
            })
        }))
    }

    fn get(&self, grade: Grade) -> Option<&Resolved> {
        self.0[grade as usize].as_ref()
    }
}

/// 没开压的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GravityWait {
    /// 产物还没从机器里搬空。
    OutputFull,
    /// 约束强度不够。
    Field {
        /// 所选等级要多少。
        need: u8,
        /// 现在有多少。
        have: u8,
    },
    /// 没有合用的约束环。
    Ring,
    /// 料不够一批。
    Items,
    /// 没接五档以上电网，或连第一段的电都没有。
    Power,
}

/// 一台压机连同它在世界和电网里的样子。
#[derive(Default)]
pub(crate) struct Row {
    pub press: Press,
    /// 做好或退回、还没放进机器的货。
    pub owed: BTreeMap<u32, u32>,
    /// 四对锚桩各自的力，没有是 0。
    pub anchors: [[u8; 2]; ANCHOR_PAIRS.len()],
    pub neighbours: u32,
    pub buffered: bool,
    pub machine: Option<Weak<RwLock<Machine>>>,
    pub index: Option<usize>,
    pub port: Option<Port>,
    pub grid_tier: u8,
    pub powered: bool,
    pub wait: Option<GravityWait>,
    pub last_ms: u64,
}

impl Row {
    pub fn strength(&self) -> u8 {
        strength(self.anchors, self.neighbours)
    }

    fn field(&self) -> Field {
        Field {
            strength: self.strength(),
            buffered: self.buffered,
            powered: self.powered,
        }
    }

    fn with<R>(&self, f: impl FnOnce(&mut Machine) -> R) -> Option<R> {
        let m = self.machine.as_ref().and_then(Weak::upgrade)?;
        let mut m = m.write().unwrap_or_else(|e| e.into_inner());
        Some(f(&mut m))
    }

    /// 送出欠着的货，装环，再看还缺什么。
    fn service(&mut self, ids: &GravityIds) {
        let mut owed = std::mem::take(&mut self.owed);
        self.with(|m| {
            for (&item, n) in &mut owed {
                *n -= m.output.insert(item, *n);
            }
        });
        owed.retain(|_, n| *n > 0);
        self.owed = owed;
        if self.press.wants_ring() {
            let fits = Grade::ALL.into_iter().filter(|g| *g >= self.press.grade);
            let taken = fits
                .filter_map(|g| Some((g, ids.get(g)?.ring)))
                .find(|&(_, ring)| self.with(|m| m.input.extract(ring, 1)) == Some(1));
            if let Some((grade, _)) = taken {
                self.press.fit_ring(grade);
            }
        }
        self.wait = self.blocked(ids);
    }

    fn blocked(&self, ids: &GravityIds) -> Option<GravityWait> {
        if self.press.phase != Phase::Idle {
            return None;
        }
        let (have, need) = (self.strength(), self.press.grade.strength());
        if !self.owed.is_empty() {
            Some(GravityWait::OutputFull)
        } else if have < need {
            Some(GravityWait::Field { need, have })
        } else if !self.press.ring_fits() {
            Some(GravityWait::Ring)
        } else if !self.holds_charge(ids) {
            Some(GravityWait::Items)
        } else {
            // 都齐了，只等这一轮的电；真拿不到就一直是这个原因。
            Some(GravityWait::Power)
        }
    }

    fn holds_charge(&self, ids: &GravityIds) -> bool {
        let Some(charge) = ids.get(self.press.grade) else {
            return false;
        };
        self.with(|m| charge.inputs.iter().all(|&(i, n)| m.input.count(i) >= n)) == Some(true)
    }

    /// 这一轮申请多少电：在压时按段，备齐待开时先要第一段的。
    fn request(&self) -> Power {
        match self.press.phase {
            Phase::Idle if self.wait == Some(GravityWait::Power) => {
                self.press.grade.peak_power() / u64::from(mw_endgame::gravity::STAGES)
            }
            _ => self.press.demand(),
        }
    }

    fn begin(&mut self, ids: &GravityIds) {
        let Some(charge) = ids.get(self.press.grade) else {
            return;
        };
        if self.holds_charge(ids) && self.press.start(self.strength()) {
            self.with(|m| {
                for &(item, n) in &charge.inputs {
                    m.input.extract(item, n);
                }
            });
            self.wait = None;
        }
    }

    fn settle(&mut self, outcome: Outcome, ids: &GravityIds) {
        match outcome {
            Outcome::Made(grade) => {
                if let Some(charge) = ids.get(grade) {
                    *self.owed.entry(charge.output).or_default() += 1;
                }
            }
            // 失稳的料先退回进料口，放不下的从出口送出。
            Outcome::Collapsed(grade) => {
                for &(item, n) in ids.get(grade).iter().flat_map(|c| &c.inputs) {
                    let back = self.with(|m| m.input.insert(item, n)).unwrap_or(0);
                    if n > back {
                        *self.owed.entry(item).or_default() += n - back;
                    }
                }
            }
        }
    }

    /// 把上一次求解以来的时间走完：供没供足电是上一次 [`Self::grant`] 记下的。
    pub(crate) fn elapse(&mut self, now_ms: u64, ids: &GravityIds) {
        let mut left = now_ms.saturating_sub(self.last_ms);
        self.last_ms = self.last_ms.max(now_ms);
        while left > 0 && !matches!(self.press.phase, Phase::Idle | Phase::Halted) {
            let (rest, outcome) = self.press.advance(left, self.field());
            if let Some(outcome) = outcome {
                self.settle(outcome, ids);
            }
            left = rest;
        }
    }

    /// 记下从现在起供没供足电；备齐待开的这时开压。
    fn grant(&mut self, granted: Power, ids: &GravityIds) {
        let asked = self.request();
        self.powered = asked > 0 && self.grid_tier >= GRAVITY_POWER_TIER && granted >= asked;
        if self.powered && self.wait == Some(GravityWait::Power) {
            self.begin(ids);
        }
    }

    fn next_ms(&self, now_ms: u64) -> u64 {
        // 等料、等电时每个整秒看一次；在压时还要停在换段和失稳的那一刻。
        let second = (now_ms / 1_000 + 1) * 1_000;
        let change = self.press.next_change_ms(self.field());
        change.map_or(second, |ms| second.min(now_ms + ms))
    }
}

/// 全部压机，宿主与电网客户端共用。
#[derive(Clone, Default)]
pub(crate) struct Presses {
    pub rows: Arc<RwLock<BTreeMap<BlockPos, Row>>>,
    pub ids: Arc<GravityIds>,
}

impl PowerClient for Presses {
    fn refuel(&mut self, grid: &mut Grid, now_ms: u64) {
        let mut rows = self.rows.write().unwrap_or_else(|e| e.into_inner());
        if rows.is_empty() {
            return;
        }
        let topo = build_topology(grid.spec());
        for row in rows.values_mut() {
            row.port = row.index.map(|i| grid.spec().stores[i].port);
            row.grid_tier = row
                .port
                .and_then(|p| topo.segment_of.get(p.node))
                .and_then(|&seg| topo.segment_tier[seg])
                .unwrap_or(0);
            row.elapse(now_ms, &self.ids);
            row.service(&self.ids);
        }
    }

    fn requests(&self, _now_ms: u64) -> Vec<LoadReq> {
        let rows = self.rows.read().unwrap_or_else(|e| e.into_inner());
        let asks = rows.values().enumerate();
        asks.filter_map(|(id, row)| {
            let (port, demand) = (row.port?, row.request());
            (demand > 0).then_some(LoadReq {
                id,
                port,
                min_tier: GRAVITY_POWER_TIER,
                demand,
            })
        })
        .collect()
    }

    fn next_event_ms(&self, now_ms: u64) -> Option<u64> {
        let rows = self.rows.read().unwrap_or_else(|e| e.into_inner());
        rows.values()
            .filter(|r| r.press.phase != Phase::Halted)
            .map(|r| r.next_ms(now_ms))
            .min()
    }

    fn step(&mut self, _now_ms: u64, granted: &[Power]) {
        let mut rows = self.rows.write().unwrap_or_else(|e| e.into_inner());
        let mut granted = granted.iter().copied();
        for row in rows.values_mut() {
            let asked = row.port.is_some() && row.request() > 0;
            let got = if asked {
                granted.next().unwrap_or(0)
            } else {
                0
            };
            row.grant(got, &self.ids);
        }
    }
}
