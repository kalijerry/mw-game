//! 登记铁轨、车站、装卸设备和变电所；列车归起点站。

use std::collections::BTreeMap;
use std::sync::Arc;

use mw_coord::gap_sq;

use crate::route::RoutePlan;
use crate::station::{Equipment, Rules, Stall, StationView};
use crate::stock::{Cargo, Loco, Wagon};
use crate::track::{Rail, Track, WAYS};
use crate::train::{Phase, Train};
use crate::Pos;

/// 起终点到线路和线路条件。
type Surveys = BTreeMap<(Pos, Pos), Option<(Arc<[Pos]>, RoutePlan)>>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Station {
    pub line: u16,
    pub slot: u16,
    pub full: bool,
    pub priority: bool,
    /// 收哪种车的货，见 [`Railway::set_takes`]。
    pub takes: u8,
    /// 缺货量，见 [`Railway::set_need`]。
    pub need: u16,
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
        let home = self.home(at).filter(|&h| {
            let train = &self.trains[&h];
            // 拆掉起点站、正开往的目的地，或者线上只剩这一对时整列车退回。
            h == at || train.dest == at || self.destinations(h, train.dest).len() < 2
        });
        self.stations.remove(&at);
        let mut back = BTreeMap::new();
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
        self.retarget();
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

    /// 车站边上的轨格：四面同层或低一层。
    pub(crate) fn platform(&self, at: Pos) -> Option<Pos> {
        [0i64, -1].into_iter().find_map(|dy| {
            WAYS.iter().find_map(|[dx, dz]| {
                let p = [at[0] + i64::from(*dx), at[1] + dy, at[2] + i64::from(*dz)];
                self.track.get(p).map(|_| p)
            })
        })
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
            full: station.full,
            priority: station.priority,
            takes: station.takes,
            need: station.need,
            stops: self.members(station.line).len() as u8,
            streak: train.map_or(0, |(_, t)| t.streak),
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
