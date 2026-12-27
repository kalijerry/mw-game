//! 全部发射台和天上的飞行。

use std::collections::BTreeMap;

use crate::pad::{Pad, CLIMB_MS, LAND_MS, TANK};
use crate::{Model, Phase, Pos, Stock, TICK_MS};

/// 天上的一样东西：返回舱，或者往回落的助推级。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Flight {
    /// 从哪座台起飞，也往那里落。
    pub pad: Pos,
    /// 型号序号。
    pub kind: u8,
    /// 是助推级，不是返回舱。
    pub booster: bool,
    /// 还有多少刻落地。
    pub left: u64,
}

/// 一座发射台的只读状态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PadView {
    /// 全世界共享的轨道站。
    pub orbit: crate::Orbit,
    /// 在做什么。
    pub phase: Phase,
    /// 转运车单程多少刻；没有转运坞为 `None`。
    pub road: Option<u64>,
    /// 转运车回坞还要多少刻。
    pub back: u64,
    /// 不自动发射。
    pub hold: bool,
    /// 台上这一枚已经放行。
    pub go: bool,
    /// 台上这一枚加满要多少罐；台上没有为 0。
    pub need: u64,
    /// 储罐里的推进剂。
    pub tank: u64,
    /// 回收区里的东西。
    pub bay: Stock,
    /// 从这座台飞出去、还没回来的。
    pub flights: Vec<Flight>,
}

/// 拆掉一座台退回的东西。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Scrapped {
    /// 没点火的火箭和回收区里的东西。
    pub goods: Stock,
    /// 推进剂罐数，连同已经加进火箭的。
    pub cans: u64,
}

/// 一个世界里的全部发射台。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Launches {
    pub(crate) orbit: crate::Orbit,
    pub(crate) models: Vec<Model>,
    /// 不满一刻的零头，毫秒。
    pub(crate) rest: u64,
    pub(crate) pads: BTreeMap<Pos, Pad>,
    pub(crate) flights: Vec<Flight>,
}

impl Launches {
    /// 按型号表新开一份。
    pub fn new(models: Vec<Model>) -> Self {
        Self {
            models,
            ..Self::default()
        }
    }

    /// 登记一座台；已有的不动。
    pub fn add_pad(&mut self, at: Pos) {
        self.pads.entry(at).or_default();
    }

    /// 拆掉一座台，返回它名下还在地上的东西；天上的照飞。
    pub fn remove_pad(&mut self, at: Pos) -> Scrapped {
        let Some(pad) = self.pads.remove(&at) else {
            return Scrapped::default();
        };
        let loaded = pad.grounded(&self.models);
        let mut goods = pad.bay;
        if let Some(m) = loaded.and_then(|l| self.models.get(usize::from(l.0))) {
            *goods.entry(m.rocket).or_default() += 1;
        }
        let cans = pad.tank + loaded.map_or(0, |l| l.1);
        Scrapped { goods, cans }
    }

    /// 全部台，按坐标排序。
    pub fn pads(&self) -> impl Iterator<Item = Pos> + '_ {
        self.pads.keys().copied()
    }

    /// 告诉一座台：转运车单程要多少刻（没有坞为 `None`），塔架、控制台和电齐不齐。
    pub fn set_site(&mut self, at: Pos, road: Option<u64>, ready: bool) {
        if let Some(pad) = self.pads.get_mut(&at) {
            pad.road = road.map(|r| r.max(1));
            pad.ready = ready;
        }
    }

    /// 改成等人按才发射，或者改回自动；不是台返回 `false`。
    pub fn set_hold(&mut self, at: Pos, hold: bool) -> bool {
        let pad = self.pads.get_mut(&at);
        pad.map(|p| (p.hold, p.go) = (hold, false)).is_some()
    }

    /// 放行台上这一枚；台上没有加满的火箭返回 `false`。
    pub fn go(&mut self, at: Pos) -> bool {
        let pad = self.pads.get_mut(&at);
        let pad = pad.filter(|p| matches!(p.phase, Phase::Count { .. }));
        pad.map(|p| p.go = true).is_some()
    }

    /// 这座台现在能不能从坞里接下一枚火箭；有助推级要落回来时不能。
    pub fn wants_rocket(&self, at: Pos) -> bool {
        let clear = self.pads.get(&at).is_some_and(Pad::clear);
        clear && !self.flights_of(at).any(|f| f.booster)
    }

    /// 转运车载上一枚火箭出发，收下返回 `true`。
    pub fn roll_out(&mut self, at: Pos, rocket: u32) -> bool {
        let kind = self.models.iter().position(|m| m.rocket == rocket);
        let kind = kind.and_then(|k| u8::try_from(k).ok());
        let wants = self.wants_rocket(at);
        match (self.pads.get_mut(&at), kind) {
            (Some(pad), Some(kind)) if wants => {
                let left = pad.road.unwrap_or(1);
                pad.phase = Phase::Roll { kind, left };
                true
            }
            _ => false,
        }
    }

    /// 储罐还能放多少罐。
    pub fn tank_room(&self, at: Pos) -> u64 {
        self.pads.get(&at).map_or(0, |p| TANK - p.tank.min(TANK))
    }

    /// 往储罐里加推进剂，返回收下的罐数。
    pub fn refill(&mut self, at: Pos, n: u64) -> u64 {
        let got = n.min(self.tank_room(at));
        if let Some(pad) = self.pads.get_mut(&at) {
            pad.tank += got;
        }
        got
    }

    /// 从回收区取至多 `n` 件，返回取到的件数。
    pub fn collect(&mut self, at: Pos, item: u32, n: u64) -> u64 {
        let Some(pad) = self.pads.get_mut(&at) else {
            return 0;
        };
        let Some(have) = pad.bay.get_mut(&item) else {
            return 0;
        };
        let got = n.min(*have);
        *have -= got;
        pad.bay.retain(|_, n| *n > 0);
        got
    }

    /// 一座台在做什么。
    pub fn phase(&self, at: Pos) -> Option<Phase> {
        self.pads.get(&at).map(|p| p.phase)
    }

    /// 回收区里的东西。
    pub fn bay(&self, at: Pos) -> Stock {
        self.pads
            .get(&at)
            .map_or_else(Stock::new, |p| p.bay.clone())
    }

    /// 一座台的状态。
    pub fn view(&self, at: Pos) -> Option<PadView> {
        let pad = self.pads.get(&at)?;
        Some(PadView {
            orbit: self.orbit,
            phase: pad.phase,
            road: pad.road,
            back: pad.back,
            hold: pad.hold,
            go: pad.go,
            need: pad
                .grounded(&self.models)
                .map_or(0, |g| self.models[usize::from(g.0)].cans),
            tank: pad.tank,
            bay: pad.bay.clone(),
            flights: self.flights_of(at).collect(),
        })
    }

    /// 型号表。
    pub fn models(&self) -> &[Model] {
        &self.models
    }

    fn flights_of(&self, at: Pos) -> impl Iterator<Item = Flight> + '_ {
        self.flights.iter().filter(move |f| f.pad == at).copied()
    }

    /// 不经火箭直接往轨道站交一批货（升降机用）；条件不足返回假。
    pub fn supply(&mut self, cargo: crate::Cargo) -> bool {
        self.orbit.deliver(cargo)
    }

    /// 按游戏时间推进。
    pub fn advance(&mut self, ms: u64) {
        self.rest += ms;
        let ticks = self.rest / TICK_MS;
        self.rest %= TICK_MS;
        for _ in 0..ticks {
            self.tick();
        }
    }

    fn tick(&mut self) {
        for f in &mut self.flights {
            f.left = f.left.saturating_sub(1);
        }
        // 没有台可落的留着，等有了再交。
        let done = self.flights.iter().any(|f| {
            f.left == 0
                && (f.booster
                    || self.orbit.can_process()
                    || self.models[usize::from(f.kind)].cargo != Some(crate::Cargo::Process))
        });
        if done && !self.pads.is_empty() {
            let (down, up) = self.flights.drain(..).partition(|f| f.left == 0);
            self.flights = up;
            let down: Vec<Flight> = down;
            for f in down {
                self.settle(f);
            }
        }
        let mut lit = Vec::new();
        for (at, pad) in &mut self.pads {
            if let Some(kind) = pad.tick(&self.models) {
                lit.push((*at, kind));
            }
        }
        for (pad, kind) in lit {
            self.lift_off(pad, kind);
        }
    }

    /// 点火：火箭换成天上的飞行。
    fn lift_off(&mut self, pad: Pos, kind: u8) {
        let Some(m) = self.models.get(usize::from(kind)) else {
            return;
        };
        let mut up = |booster, ms: u64| {
            self.flights.push(Flight {
                pad,
                kind,
                booster,
                left: (ms / TICK_MS).max(1),
            });
        };
        for batch in 0..u64::from(m.batches.max(1)) {
            up(false, m.mission_ms + batch * m.batch_gap_ms);
        }
        if m.booster.is_some() {
            up(true, CLIMB_MS + LAND_MS);
        }
        self.flights.sort_unstable();
    }

    /// 一趟飞行落地，交货。起飞的台没了就落到最近的一座。
    fn settle(&mut self, f: Flight) {
        let far = |p: &Pos| {
            let gap = |i: usize| i128::from(p[i]) - i128::from(f.pad[i]);
            gap(0).pow(2) + gap(1).pow(2) + gap(2).pow(2)
        };
        let near = self.pads.keys().copied().min_by_key(|p| (far(p), *p));
        let pad = near.and_then(|p| self.pads.get_mut(&p));
        let (Some(pad), Some(m)) = (pad, self.models.get(usize::from(f.kind))) else {
            return;
        };
        if !f.booster && m.cargo.is_some_and(|c| !self.orbit.deliver(c)) {
            self.flights.push(f);
            return;
        }
        let booster = m.booster.map(|item| (item, 1));
        let gains = m.gains.iter().copied().filter(|_| !f.booster);
        for (item, n) in gains.chain(booster.filter(|_| f.booster)) {
            *pad.bay.entry(item).or_default() += n;
        }
    }
}
