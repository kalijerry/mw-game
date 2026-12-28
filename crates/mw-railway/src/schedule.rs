//! 调度和运行图：车站的发车规则、正点记录，和给任务书用的运行记录。
//!
//! 车站可设发车间隔（按游戏时钟的整班次走）、装满才走和优先线路。设了间隔的线路，起点站
//! 相邻两次发车正好差一班算正点：一个往返要赶得上下一班。

use std::collections::BTreeMap;

use crate::site::{within, Railway};
use crate::station::MAX_SLOT;
use crate::stock::Cargo;
use crate::train::Phase;
use crate::{Pos, STATION_TICKS};

/// 记交货和运行记录时两座车站水平至少要隔多远：挨着的两站来回倒货不算运输。
pub const HAUL_DISTANCE: i32 = 128;
/// 连续正点几班记一次。
pub const STREAK: u64 = 5;
/// 间隔不超过这么多秒的线路算高频线。
pub const FAST_SLOT: u16 = 120;
/// 挂到这么多节且全部装满算重载列车。
pub const HEAVY_CARS: usize = 8;

/// 运行记录的种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Event {
    /// 按运行图正点发车。
    OnTime,
    /// 高频线上正点发车。
    Fast,
    /// 连续 [`STREAK`] 班正点。
    Streak,
    /// 起点站每节车都装满才发。
    Full,
    /// 编组后的混编列车发车。
    Mixed,
    /// 重载列车发车。
    Heavy,
    /// 在会让处等过别的车之后继续开。
    Meet,
    /// 发车时线网上已经另有两列车在跑。
    Busy,
    /// 优先线路在别的车在跑时发车。
    Express,
    /// 从带两个以上目的地的起点站发车。
    Split,
    /// 往设了缺货量的目的地发车。
    Demand,
}

impl Event {
    /// 任务书计数用的名字，前面加 `rail:`。
    pub fn name(self) -> &'static str {
        match self {
            Self::OnTime => "on_time",
            Self::Fast => "fast",
            Self::Streak => "streak",
            Self::Full => "full",
            Self::Mixed => "mixed",
            Self::Heavy => "heavy",
            Self::Meet => "meet",
            Self::Busy => "busy",
            Self::Express => "express",
            Self::Split => "split",
            Self::Demand => "demand",
        }
    }
}

/// 上次取走之后，跨过 [`HAUL_DISTANCE`] 卸下的货、跑成的趟数和运行记录。只给任务计数，不入档。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Delivered {
    /// 各种货卸下多少：件数或毫升。
    pub cargo: BTreeMap<Cargo, u64>,
    /// 各种机车卸空了几趟，顺序同 [`crate::Loco::ALL`]。
    pub trips: [u32; 3],
    /// 各种运行记录发生了几次。
    pub events: BTreeMap<Event, u32>,
}

impl Railway {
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

    /// 设这座车站是否装满才发车；不是车站返回 `false`。
    pub fn set_wait_full(&mut self, at: Pos, on: bool) -> bool {
        self.stations.get_mut(&at).map(|s| s.full = on).is_some()
    }

    /// 设这条线是否优先：两端任一座车站设了就算。不是车站返回 `false`。
    pub fn set_priority(&mut self, at: Pos, on: bool) -> bool {
        self.stations
            .get_mut(&at)
            .map(|s| s.priority = on)
            .is_some()
    }

    /// `home` 的线路是否优先。
    pub(crate) fn express(&self, home: Pos) -> bool {
        let line = self.stations.get(&home).map_or(0, |s| s.line);
        self.members(line).iter().any(|p| self.stations[p].priority)
    }

    /// 这条线两端够远，记交货和运行记录。
    pub(crate) fn far(&self, home: Pos) -> bool {
        let other = self.partner(home);
        other.is_some_and(|p| !within(home, p, HAUL_DISTANCE - 1))
    }

    /// 记一次运行记录；短途线路不记。
    pub(crate) fn note(&mut self, home: Pos, event: Event) {
        if self.far(home) {
            *self.delivered.events.entry(event).or_default() += 1;
        }
    }

    /// 起点站发出一班载货车后记分线和按需发车。
    pub(crate) fn note_routing(&mut self, home: Pos, dest: Pos) {
        let loaded = self.trains.get(&home).is_some_and(|t| t.loaded() > 0);
        if !loaded {
            return;
        }
        if self.destinations(home, dest).len() >= 2 {
            self.note(home, Event::Split);
        }
        if self.stations.get(&dest).is_some_and(|s| s.need > 0) {
            self.note(home, Event::Demand);
        }
    }

    /// `home` 的列车刚从 `here` 发车：对运行图，记发车时的几种情形。
    pub(crate) fn departed(&mut self, home: Pos, here: Pos, full: bool) {
        let others = self
            .trains
            .iter()
            .filter(|(&h, t)| h != home && t.phase == Phase::Running)
            .count();
        let express = self.express(home);
        let slot = self.stations.get(&here).map_or(0, |s| s.slot);
        let now = self.clock / STATION_TICKS;
        let Some(train) = self.trains.get_mut(&home) else {
            return;
        };
        let loaded = train.loaded() > 0;
        let mixed = train.cars.iter().any(|c| c.wagon != train.cars[0].wagon);
        let heavy = full && loaded && train.cars.len() >= HEAVY_CARS;
        let mut happened = Vec::new();
        // 运行图只看起点站：上一班发过，这一班正好又发，就是正点。
        if here == home {
            if slot > 0 {
                if train.last_departure > 0 {
                    if now - train.last_departure == u64::from(slot) {
                        train.streak += 1;
                        happened.push(Event::OnTime);
                        if slot <= FAST_SLOT {
                            happened.push(Event::Fast);
                        }
                        if train.streak % STREAK == 0 {
                            happened.push(Event::Streak);
                        }
                    } else {
                        train.streak = 0;
                    }
                }
                train.last_departure = now;
            } else {
                train.last_departure = 0;
                train.streak = 0;
            }
            if full && loaded {
                happened.push(Event::Full);
            }
            if mixed && loaded {
                happened.push(Event::Mixed);
            }
            if heavy {
                happened.push(Event::Heavy);
            }
        }
        if others >= 2 {
            happened.push(Event::Busy);
        }
        if express && others >= 1 {
            happened.push(Event::Express);
        }
        for event in happened {
            self.note(home, event);
        }
    }
}
