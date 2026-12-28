//! 停站时的一秒：编组、卸货、装货、发车。

use std::collections::BTreeSet;
use std::sync::Arc;

use crate::route::{self, capacity, RoutePlan};
use crate::site::Railway;
use crate::station::{Stall, StationIo};
use crate::stock::{Car, Cargo, Loco, Wagon, MAX_CARS};
use crate::train::{Phase, Train};
use crate::{yard, Pos};

/// 有货但没装满时最多再等几秒。
const PATIENCE: u64 = 10;
/// 多少格线路用一份燃料。
const FUEL_SPAN: u64 = 128;
/// 起点站给机车留够这么多趟往返的燃料，多出来的才当货装走。
const FUEL_RESERVE: u64 = 8;
/// 一份水和柴油的毫升数。
const WATER: u64 = 200;
const DIESEL: u64 = 100;
/// 混编列车在起点站每节车多编几秒。
const SHUNT: u64 = 5;

impl Railway {
    /// 起点站进货格里有机车就编一列车，停着的车继续挂货车。
    pub(crate) fn assemble(&mut self, at: Pos, io: &mut dyn StationIo) {
        let Some(platform) = self.platform(at) else {
            return;
        };
        let Some(dest) = self.partner(at) else {
            return;
        };
        if self.home(at).is_none() {
            let block = self.track.block(platform);
            if block.is_some_and(|b| self.held(None).contains(&b)) {
                return;
            }
            let have = io.stock(at);
            let Some(loco) = Loco::ALL.into_iter().find(|&l| {
                let item = self.loco_item(l);
                have.iter().any(|&(c, n)| c == item && n > 0)
            }) else {
                return;
            };
            if io.take(at, self.loco_item(loco), 1) == 0 {
                return;
            }
            self.trains.insert(
                at,
                Train {
                    loco,
                    cars: Vec::new(),
                    phase: Phase::Dwell,
                    away: false,
                    path: vec![platform],
                    head: 0,
                    reserved: 0,
                    goal: platform,
                    limit: 0,
                    waited: 0,
                    ash: 0,
                    unloading: false,
                    last_departure: 0,
                    streak: 0,
                    halted: false,
                    dest,
                },
            );
        }
        let items: Vec<Cargo> = Wagon::ALL.iter().map(|&w| self.wagon_item(w)).collect();
        let Some(train) = self.trains.get_mut(&at) else {
            return;
        };
        if train.phase != Phase::Dwell || train.away {
            return;
        }
        for (i, &item) in items.iter().enumerate() {
            while train.cars.len() < MAX_CARS && io.take(at, item, 1) == 1 {
                train.cars.push(Car::new(Wagon::ALL[i]));
            }
        }
    }

    /// 停用的线路：停在起点站的空车退回出货一侧，退不下的留着下一秒再退。
    pub(crate) fn disband(&mut self, at: Pos, io: &mut dyn StationIo) {
        let loco_item = |t: &Train| self.loco_item(t.loco);
        let Some((item, wagon)) = self
            .trains
            .get(&at)
            .filter(|t| t.phase == Phase::Dwell && !t.away && t.loaded() == 0)
            .map(|t| (loco_item(t), t.cars.last().map(|c| c.wagon)))
        else {
            return;
        };
        match wagon {
            Some(w) => {
                let item = self.wagon_item(w);
                if io.put(at, item, 1) == 1 {
                    if let Some(t) = self.trains.get_mut(&at) {
                        t.cars.pop();
                    }
                }
            }
            None => {
                if io.put(at, item, 1) == 1 {
                    self.trains.remove(&at);
                }
            }
        }
    }

    /// `home` 的列车停在站里的一秒。返回停工原因。
    pub(crate) fn dwell(&mut self, home: Pos, io: &mut dyn StationIo) -> Option<Stall> {
        self.pick_destination(home, io);
        let partner = self.partner(home)?;
        let train = self.trains.get(&home)?;
        let (here, there) = if train.away {
            (partner, home)
        } else {
            (home, partner)
        };
        let Some(goal) = self.platform(there) else {
            return Some(Stall::NoTrack);
        };
        let from = train.path[0];
        if self.track.get(from).is_none() {
            return Some(Stall::NoTrack);
        }
        let (mine, theirs) = (self.equipment_of(here), self.equipment_of(there));
        if let Err(stall) = self.unload(home, here, &mine, io) {
            return stall;
        }
        let Some((path, plan)) = self.survey(from, goal) else {
            return Some(Stall::NoPath);
        };
        let train = self.trains.get_mut(&home)?;
        train.limit = capacity(train.loco.pull(), plan.ruling);
        if train.weight() > train.limit {
            return Some(Stall::TooHeavy);
        }
        let loco = train.loco;
        if loco == Loco::Electric && !plan.wired {
            return Some(Stall::NoWire);
        }
        if loco == Loco::Electric && !self.supplied(&path) {
            return Some(Stall::NoPower);
        }
        // 往返的燃料都在起点站装，回程不再要。
        let legs = if here == home { 2 } else { 0 };
        let units = legs * plan.length.div_ceil(FUEL_SPAN).max(1);
        let fuel: Vec<(Cargo, u64)> = match loco {
            Loco::Steam => vec![
                (Cargo::Item(self.rules.coal), units),
                (Cargo::Fluid(self.rules.water), units * WATER),
            ],
            Loco::Diesel => vec![(Cargo::Fluid(self.rules.diesel), units * DIESEL)],
            Loco::Electric => Vec::new(),
        };
        // 煤、水、柴油也能当货运：先给自己留够几趟，免得把燃料全运走。
        let kept: Vec<(Cargo, u64)> = fuel.iter().map(|&(c, n)| (c, n * FUEL_RESERVE)).collect();
        let before = self.trains.get(&home)?.loaded();
        let blocked = self.fill(home, here, (&mine, &theirs), &kept, io);
        let train = self.trains.get_mut(&home)?;
        // 还在往上装就不算等。
        train.waited = if train.loaded() > before {
            0
        } else {
            train.waited + 1
        };
        let mut kinds: BTreeSet<Wagon> = train.cars.iter().map(|c| c.wagon).collect();
        let mixed = kinds.len() > 1;
        kinds.clear();
        if mixed && !train.away {
            let length = yard::needed(train.cars.len());
            if yard::tracks(&self.track, here, length) < yard::YARD_TRACKS {
                return Some(Stall::NoYard);
            }
        }
        let shunting = if mixed && !train.away {
            SHUNT * train.cars.len() as u64
        } else {
            0
        };
        let spare = train.limit - train.weight();
        let goal_station = if train.away { home } else { partner };
        // 设了缺货量时，对面要的都装上了也算装满。
        let train = self.trains.get(&home)?;
        let sated = self.sated(goal_station, train, &kept, here, io);
        let full = sated || train.cars.iter().all(|c| c.room(spare) == 0);
        let (slot, wait_full) = self
            .stations
            .get(&here)
            .map_or((0, false), |s| (u64::from(s.slot), s.full));
        let train = self.trains.get(&home)?;
        // 回程空车也走；起点站有货才发，省燃料。
        let worth = train.away || train.loaded() > 0;
        let due = slot == 0 || (self.clock / crate::STATION_TICKS) % slot == 0;
        let ready = if wait_full {
            full && train.loaded() > 0
        } else {
            slot > 0 || (full && train.loaded() > 0) || train.waited >= PATIENCE
        };
        if train.cars.is_empty() || !worth || !due || !ready || train.waited < shunting {
            // 回程捎不捎货都行，缺设备只在起点站提。
            return blocked.filter(|_| !train.away);
        }
        let stall = self.depart(home, here, goal, &fuel, io);
        if stall.is_none() {
            if here == home {
                self.note_routing(home, partner);
            }
            self.departed(home, here, full);
        }
        stall
    }

    /// 从 `from` 到 `goal` 的线路和它的条件；铁轨不变就用上次量的。
    fn survey(&mut self, from: Pos, goal: Pos) -> Option<(Arc<[Pos]>, RoutePlan)> {
        if let Some(known) = self.surveys.get(&(from, goal)) {
            return known.clone();
        }
        let path = route::find(&self.track, from, goal, None, &BTreeSet::new());
        let found = path.map(|p| {
            let plan = RoutePlan::of(&self.track, &p);
            (Arc::from(p), plan)
        });
        self.surveys.insert((from, goal), found.clone());
        found
    }

    fn depart(
        &mut self,
        home: Pos,
        here: Pos,
        goal: Pos,
        fuel: &[(Cargo, u64)],
        io: &mut dyn StationIo,
    ) -> Option<Stall> {
        let have = io.stock(here);
        let enough = fuel
            .iter()
            .all(|&(c, n)| n == 0 || have.iter().any(|&(h, m)| h == c && m >= n));
        if !enough {
            return Some(Stall::NoFuel);
        }
        let held = self.held(Some(home));
        let train = self.trains.get_mut(&home)?;
        train.goal = goal;
        if let Err(stall) = crate::run::reserve(&self.track, train, &held) {
            return Some(stall);
        }
        for &(cargo, n) in fuel {
            io.take(here, cargo, n);
            if cargo == Cargo::Item(self.rules.coal) {
                train.ash += n;
            }
        }
        train.phase = Phase::Running;
        train.waited = 0;
        None
    }
}
