//! 一条通车的升降线：会车站、供能方式、发车和收车。

use std::collections::{BTreeMap, BTreeSet};

use crate::{Cable, Climber, Direction, Trip};

/// 导电芯自身占掉的承重，公斤。
pub const CORE_KG: u32 = 6_000;
/// 同向两班之间最少隔多少游戏毫秒。
const HEADWAY_MS: u64 = 30_000;
/// 一吨爬一段耗多少能量。
const UNIT_PER_TONNE: u64 = 100;

/// 沿线供能方式。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Supply {
    /// 地面激光照射：不压缆，越高损耗越大。
    Laser,
    /// 缆里走导电芯：占承重，损耗固定，下行能回送电网。
    Core,
}

impl Supply {
    /// 一趟的（取电，回送），按“吨乘段数的理想能耗”的千分之几。
    pub fn permille(self, direction: Direction, segments: u32) -> (u64, u64) {
        match (self, direction) {
            // 激光：缆越长照得越远，损耗按段数往上加。
            (Supply::Laser, Direction::Up) => (1_200 + u64::from(segments) * 15, 0),
            (Supply::Laser, Direction::Down) => (0, 0),
            (Supply::Core, Direction::Up) => (1_250, 0),
            (Supply::Core, Direction::Down) => (0, 400),
        }
    }
}

/// 不能发车的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// 缆还没接到锚点。
    NotAnchored,
    /// 超过这种爬升器的载货量。
    Cargo,
    /// 缆上总重会超过承重。
    Overload,
    /// 和前一班贴得太近。
    Headway,
    /// 会在没有会车站的地方和另一班交错。
    Passing,
}

/// 一趟到站。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Arrival {
    /// 发车时给的编号。
    pub id: u64,
    /// 行程。
    pub trip: Trip,
    /// 这趟从电网取的能量。
    pub drawn: u64,
    /// 制动回送电网的能量。
    pub returned: u64,
}

/// 一条升降线。
#[derive(Clone, Debug)]
pub struct Line {
    cable: Cable,
    supply: Supply,
    stations: BTreeSet<u32>,
    running: BTreeMap<u64, Trip>,
    next: u64,
}

impl Line {
    /// 用一根缆开线。
    pub fn new(cable: Cable, supply: Supply) -> Line {
        Line {
            cable,
            supply,
            stations: BTreeSet::new(),
            running: BTreeMap::new(),
            next: 0,
        }
    }

    /// 缆。
    pub fn cable(&self) -> &Cable {
        &self.cable
    }

    /// 在途的班次。
    pub fn running(&self) -> impl Iterator<Item = (&u64, &Trip)> {
        self.running.iter()
    }

    /// 在某一段装会车站；装不下（超出缆长）返回假。
    pub fn add_station(&mut self, segment: u32) -> bool {
        segment < self.cable.anchor().segments() && self.stations.insert(segment)
    }

    /// 爬升器和货能用的承重。
    pub fn payload_limit_kg(&self) -> u32 {
        let core = match self.supply {
            Supply::Laser => 0,
            Supply::Core => CORE_KG,
        };
        self.cable.capacity_kg().saturating_sub(core)
    }

    /// 发一班车。下行从轨道站发，上行从锚点发。
    pub fn dispatch(
        &mut self,
        now_ms: u64,
        climber: Climber,
        direction: Direction,
        cargo_kg: u32,
    ) -> Result<u64, Refusal> {
        if !self.cable.anchored() {
            return Err(Refusal::NotAnchored);
        }
        if cargo_kg > climber.cargo_kg() {
            return Err(Refusal::Cargo);
        }
        let trip = Trip {
            climber,
            direction,
            cargo_kg,
            departed_ms: now_ms,
        };
        let segments = self.cable.anchor().segments();
        let live = || {
            self.running
                .values()
                .filter(move |t| t.arrives_ms(segments) > now_ms)
        };
        let weight = |t: &Trip| t.climber.tare_kg() + t.cargo_kg;
        if live().map(weight).sum::<u32>() + weight(&trip) > self.payload_limit_kg() {
            return Err(Refusal::Overload);
        }
        for other in live() {
            if other.direction == direction && now_ms < other.departed_ms + HEADWAY_MS {
                return Err(Refusal::Headway);
            }
            if let Some(at) = trip.crossing(other, segments) {
                if !self.stations.contains(&((at / 1_000) as u32)) {
                    return Err(Refusal::Passing);
                }
            }
        }
        self.next += 1;
        self.running.insert(self.next, trip);
        Ok(self.next)
    }

    /// 收下到 `now_ms` 为止到站的班次，按到达先后排列。
    pub fn settle(&mut self, now_ms: u64) -> Vec<Arrival> {
        let segments = self.cable.anchor().segments();
        let mut done: Vec<(u64, u64)> = self
            .running
            .iter()
            .filter(|(_, t)| t.arrives_ms(segments) <= now_ms)
            .map(|(id, t)| (t.arrives_ms(segments), *id))
            .collect();
        done.sort_unstable();
        done.into_iter()
            .filter_map(|(_, id)| {
                let trip = self.running.remove(&id)?;
                let (drawn, returned) = self.energy(&trip);
                Some(Arrival {
                    id,
                    trip,
                    drawn,
                    returned,
                })
            })
            .collect()
    }

    /// 一趟的（取电，回送）。
    pub fn energy(&self, trip: &Trip) -> (u64, u64) {
        let segments = u64::from(self.cable.anchor().segments());
        let tonnes = u64::from(trip.climber.tare_kg() + trip.cargo_kg).div_ceil(1_000);
        let ideal = tonnes * segments * UNIT_PER_TONNE;
        let segments = self.cable.anchor().segments();
        let (drawn, returned) = self.supply.permille(trip.direction, segments);
        (ideal * drawn / 1_000, ideal * returned / 1_000)
    }
}
