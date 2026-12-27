//! 登记铁轨、车站、装卸设备和变电所；列车归起点站。

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use mw_coord::{delta, gap_sq};

use crate::route::RoutePlan;
use crate::station::{Equipment, Rules, Stall, StationView, MAX_LINE, MAX_SLOT};
use crate::stock::{Cargo, Loco, Wagon};
use crate::track::{Rail, Track, WAYS};
use crate::train::{Phase, Train};
use crate::Pos;

/// 装卸设备离车站最远多少格（水平）。
pub(crate) const REACH: i32 = 24;

/// 起终点到线路和线路条件。
type Surveys = BTreeMap<(Pos, Pos), Option<(Arc<[Pos]>, RoutePlan)>>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Station {
    pub line: u16,
    pub slot: u16,
    /// 不入档，每秒重算。
    pub stall: Option<Stall>,
}

/// 一个世界里的铁路。
#[derive(Clone, Debug, Default)]
pub struct Railway {
    pub(crate) rules: Rules,
    pub(crate) track: Track,
    pub(crate) stations: BTreeMap<Pos, Station>,
    pub(crate) equipment: BTreeMap<Pos, Equipment>,
    /// 变电所和它现在有没有电。
    pub(crate) substations: BTreeMap<Pos, bool>,
    pub(crate) trains: BTreeMap<Pos, Train>,
    /// 量过的线路，改了铁轨就清掉；不入档。
    pub(crate) surveys: Surveys,
    /// 走过的刻数，运行图按它对表。
    pub(crate) clock: u64,
    /// 不满一刻的零头，毫秒。
    pub(crate) rest: u64,
    /// 还没取走的交货记录。
    pub(crate) delivered: crate::Delivered,
}

pub(crate) fn within(a: Pos, b: Pos, reach: i32) -> bool {
    gap_sq(a[0], b[0]) + gap_sq(a[2], b[2]) <= i64::from(reach).pow(2)
}

impl Railway {
    /// 空的铁路。
    pub fn new(rules: Rules) -> Self {
        Self {
            rules,
            ..Self::default()
        }
    }

    /// 铁轨拓扑。
    pub fn track(&self) -> &Track {
        &self.track
    }

    /// 放下或换掉一格铁轨。
    pub fn set_rail(&mut self, at: Pos, rail: Rail) {
        if self.track.set(at, rail) {
            self.stale_limits();
        }
    }

    /// 拆掉一格铁轨。
    pub fn remove_rail(&mut self, at: Pos) {
        if self.track.remove(at) {
            self.stale_limits();
        }
    }

    /// 线路变了，停着的车下次发车前重算牵引定数。
    fn stale_limits(&mut self) {
        self.surveys.clear();
        for t in self.trains.values_mut() {
            if t.phase == Phase::Dwell {
                t.limit = 0;
            }
        }
    }

    /// 登记一座车站；已经有的不动。
    pub fn add_station(&mut self, at: Pos) {
        self.stations.entry(at).or_default();
    }

    /// 拆掉一座车站，返回跟着它掉落的货和车辆（车辆按物品编号）。
    /// 起点站拆掉时整列车连货退回，不丢东西。
    pub fn remove_station(&mut self, at: Pos) -> Vec<(Cargo, u64)> {
        let partner = self.partner(at);
        self.stations.remove(&at);
        let mut back = BTreeMap::new();
        let home = [Some(at), partner]
            .into_iter()
            .flatten()
            .find(|p| self.trains.contains_key(p));
        if let Some(train) = home.and_then(|h| self.trains.remove(&h)) {
            *back.entry(self.loco_item(train.loco)).or_default() += 1;
            for car in train.cars {
                *back.entry(self.wagon_item(car.wagon)).or_default() += 1;
                for (cargo, n) in car.load {
                    *back.entry(cargo).or_default() += n;
                }
            }
            if train.ash > 0 {
                *back.entry(Cargo::Item(self.rules.ash)).or_default() += train.ash;
            }
        }
        back.into_iter().collect()
    }

    /// 放下一台装卸设备。
    pub fn add_equipment(&mut self, at: Pos, kind: Equipment) {
        self.equipment.insert(at, kind);
    }

    /// 放下一座变电所，新放的没电。
    pub fn add_substation(&mut self, at: Pos) {
        self.substations.entry(at).or_insert(false);
    }

    /// 拆掉这一格的装卸设备或变电所。
    pub fn remove_fixture(&mut self, at: Pos) {
        self.equipment.remove(&at);
        self.substations.remove(&at);
    }

    /// 告诉某座变电所这一段有没有电。
    pub fn set_powered(&mut self, at: Pos, on: bool) {
        if let Some(p) = self.substations.get_mut(&at) {
            *p = on;
        }
    }

    /// 全部装卸设备和变电所的位置。
    pub fn fixtures(&self) -> impl Iterator<Item = Pos> + '_ {
        let equipment = self.equipment.keys().copied();
        equipment.chain(self.substations.keys().copied())
    }

    /// 全部车站。
    pub fn stations(&self) -> impl Iterator<Item = Pos> + '_ {
        self.stations.keys().copied()
    }

    /// 全部变电所。
    pub fn substations(&self) -> impl Iterator<Item = Pos> + '_ {
        self.substations.keys().copied()
    }

    /// 设线路号，0 是停用（停在起点站的空车退回出货一侧）。
    /// 号太大、不是车站、车在外面或车上有货时返回 `false`。
    pub fn set_line(&mut self, at: Pos, line: u16) -> bool {
        let Some(old) = self.stations.get(&at).map(|s| s.line) else {
            return false;
        };
        if line > MAX_LINE {
            return false;
        }
        if old == line {
            return true;
        }
        let home = self.home(at);
        let busy = home
            .and_then(|h| self.trains.get(&h))
            .is_some_and(|t| t.phase == Phase::Running || t.away || t.loaded() > 0);
        if busy {
            return false;
        }
        if line != 0 {
            // 换号时列车跟着起点站走，同号对端照旧。
            if home.is_some_and(|h| h != at) {
                return false;
            }
        }
        if let Some(s) = self.stations.get_mut(&at) {
            s.line = line;
        }
        true
    }

    /// 设发车间隔（秒），0 是装满或等够了就走。
    pub fn set_slot(&mut self, at: Pos, slot: u16) -> bool {
        match self.stations.get_mut(&at) {
            Some(s) if slot <= MAX_SLOT => {
                s.slot = slot;
                true
            }
            _ => false,
        }
    }

    /// 车站边上的轨格：四面同层或低一层。
    pub(crate) fn platform(&self, at: Pos) -> Option<Pos> {
        [0i64, -1].into_iter().find_map(|dy| {
            WAYS.iter().find_map(|[dx, dz]| {
                let p = [at[0] + i64::from(*dx), at[1] + dy, at[2] + i64::from(*dz)];
                self.track.get(p).map(|_| p)
            })
        })
    }

    /// 同号的全部车站，按坐标排序。
    pub(crate) fn same_line(&self, line: u16) -> impl Iterator<Item = Pos> + '_ {
        self.stations
            .iter()
            .filter(move |(_, s)| line > 0 && s.line == line)
            .map(|(&p, _)| p)
    }

    /// 同线的另一座车站；号上多于两座时只认坐标靠前的两座。
    pub fn partner(&self, at: Pos) -> Option<Pos> {
        let line = self.stations.get(&at)?.line;
        let mut pair = self.same_line(line).take(2);
        let (a, b) = (pair.next()?, pair.next()?);
        match at {
            p if p == a => Some(b),
            p if p == b => Some(a),
            _ => None,
        }
    }

    /// `at` 这条线的列车归哪座车站。
    pub(crate) fn home(&self, at: Pos) -> Option<Pos> {
        [Some(at), self.partner(at)]
            .into_iter()
            .flatten()
            .find(|p| self.trains.contains_key(p))
    }

    /// `station` 名下各种设备的台数；设备归最近的车站。
    pub(crate) fn equipment_of(&self, station: Pos) -> [u32; 6] {
        let mut out = [0; 6];
        for (&at, kind) in &self.equipment {
            let far = |s: Pos| gap_sq(s[0], at[0]) + gap_sq(s[2], at[2]);
            let near = self.stations.keys().map(|&s| (far(s), s)).min();
            if near.is_some_and(|(_, s)| s == station && within(s, at, REACH)) {
                out[Equipment::ALL.iter().position(|e| e == kind).unwrap_or(0)] += 1;
            }
        }
        out
    }

    /// 能给长 `length` 格的线路供电的变电所够不够：每 256 格要一座，离线路 8 格以内。
    pub(crate) fn supplied(&self, path: &[Pos]) -> bool {
        let need = (path.len() as u64).div_ceil(256).max(1);
        let near: BTreeSet<Pos> = self
            .substations
            .iter()
            .filter(|(s, &on)| {
                on && path
                    .iter()
                    .any(|p| within(*p, **s, 8) && delta(p[1], s[1]).abs() <= 8)
            })
            .map(|(&s, _)| s)
            .collect();
        near.len() as u64 >= need
    }

    pub(crate) fn loco_item(&self, loco: Loco) -> Cargo {
        let i = Loco::ALL.iter().position(|l| *l == loco).unwrap_or(0);
        Cargo::Item(self.rules.locos[i])
    }

    pub(crate) fn wagon_item(&self, wagon: Wagon) -> Cargo {
        let i = Wagon::ALL.iter().position(|w| *w == wagon).unwrap_or(0);
        Cargo::Item(self.rules.wagons[i])
    }

    /// 车站页面的内容；不是车站为 `None`。
    pub fn view(&self, at: Pos) -> Option<StationView> {
        let station = self.stations.get(&at)?;
        let home = self.home(at);
        let train = home.and_then(|h| self.trains.get(&h).map(|t| (h, t)));
        Some(StationView {
            line: station.line,
            slot: station.slot,
            partner: self.partner(at),
            train: train.map(|(_, t)| {
                let cars = t.cars.iter().map(|c| (c.wagon, c.loaded())).collect();
                (t.loco, cars)
            }),
            running: train.is_some_and(|(_, t)| t.phase == Phase::Running),
            here: train.is_some_and(|(h, t)| t.phase == Phase::Dwell && (h == at) != t.away),
            equipment: self.equipment_of(at),
            stall: station.stall,
        })
    }
}
