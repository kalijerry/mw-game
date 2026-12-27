//! 通缆后的爬升器班次：装一舱货上行到轨道站交付，再空车下来。
//!
//! 缆上只有一条道，两车只能在会车站交错。锚点按固定班表发车：装了几座会车站，就把一个
//! 来回（上行加下行）等分成几加一班，第 `i` 台爬升器只在第 `i` 班的时刻离地。这样任意两车
//! 只会在会车站的高度相遇。只有一台爬升器时不用等班次，有货就走。

use mw_tether::{Climber, Direction, Trip};
use mw_world::BlockPos;

use crate::site::{AnchorIo, State};

/// 一舱货的重量，公斤（暂定）。
pub const POD_KG: u32 = 10_000;
/// 一根缆最多装几座会车站；再多爬升器连自重带货超过缆的承重。
pub const MAX_STATIONS: u8 = 2;
/// 一根缆最多跑几台爬升器。
pub const MAX_CLIMBERS: usize = MAX_STATIONS as usize + 1;

/// 爬升器能往轨道站送的货舱。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pod {
    /// 电池舱。
    Power,
    /// 水舱。
    Water,
}

/// 正在跑的一班车。
#[derive(Clone, Copy, Debug)]
pub(crate) struct Haul {
    pub(crate) pod: Pod,
    /// 从发车起走过的毫秒：先上行，交货后下行。
    pub(crate) ms: u64,
}

/// 单程毫秒。
pub(crate) fn one_way(segments: u32) -> u64 {
    let trip = Trip {
        climber: Climber::Freight,
        direction: Direction::Up,
        cargo_kg: POD_KG,
        departed_ms: 0,
    };
    trip.arrives_ms(segments)
}

impl State {
    fn top(&self) -> u64 {
        one_way(self.cable.anchor().segments())
    }

    /// 正在上行的车数；只有上行耗电。
    pub(crate) fn hauling_up(&self) -> u64 {
        let top = self.top();
        self.cars.iter().flatten().filter(|h| h.ms < top).count() as u64
    }

    /// 离第 `car` 台下一个发车时刻还有多少毫秒。
    fn until_slot(&self, car: usize) -> u64 {
        if self.climbers <= 1 {
            return 0;
        }
        let round = self.top() * 2;
        let slot = round / (u64::from(self.stations) + 1) * car as u64;
        (slot + round - self.clock) % round
    }

    /// 车都在地面时装上进货格里等着的会车站和爬升器。
    fn fit(&mut self, at: BlockPos, io: &mut dyn AnchorIo) {
        if self.cars.iter().any(Option::is_some) {
            return;
        }
        self.core = self.core || io.take_core(at);
        while self.stations < MAX_STATIONS && io.take_station(at) {
            self.stations += 1;
        }
        while self.climbers <= self.stations && io.take_climber(at) {
            self.climbers += 1;
        }
    }

    /// 进货格里有装得上的东西：先停发，等车都回到地面。
    fn refit_waiting(&self, at: BlockPos, io: &mut dyn AnchorIo) -> bool {
        let station = self.stations < MAX_STATIONS && io.has_station(at);
        let core = !self.core && io.has_core(at);
        station || core || (self.climbers <= self.stations && io.has_climber(at))
    }

    /// 通缆后按游戏时间跑车；分几步推进结果一致。上行缺电时全线停住，班表不错位。
    pub(crate) fn run(&mut self, at: BlockPos, mut left: u64, io: &mut dyn AnchorIo) {
        let top = self.top();
        loop {
            self.fit(at, io);
            if self.climbers == 0 {
                return;
            }
            let hold = self.refit_waiting(at, io);
            for car in 0..usize::from(self.climbers) {
                if !hold && self.cars[car].is_none() && self.until_slot(car) == 0 {
                    self.cars[car] = io.take_pod(at).map(|pod| Haul { pod, ms: 0 });
                }
            }
            if left == 0 || (self.demand() > 0 && !self.powered) {
                return;
            }
            // 走到下一件事：某车到顶、某车落地，或某台空车的发车时刻。
            let mut step = left;
            let mut any = false;
            for car in 0..usize::from(self.climbers) {
                let next = match self.cars[car] {
                    Some(h) => {
                        any = true;
                        if h.ms < top {
                            top - h.ms
                        } else {
                            top * 2 - h.ms
                        }
                    }
                    None => match self.until_slot(car) {
                        0 => continue,
                        wait => wait,
                    },
                };
                step = step.min(next);
            }
            // 全在地面又没货：只走班表的钟。
            if !any && self.climbers == 1 {
                return;
            }
            left -= step;
            self.clock = (self.clock + step) % (top * 2);
            for slot in &mut self.cars {
                let Some(haul) = slot else { continue };
                haul.ms += step;
                if haul.ms == top {
                    io.deliver(haul.pod);
                } else if haul.ms == top * 2 {
                    *slot = None;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
