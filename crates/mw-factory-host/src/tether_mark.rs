//! 缆绳和爬升器的画面数据：缆放到哪、车走到哪。
//!
//! 单机直接读，联机由服务端算好随 `MWG1` 回给客户端；高度只在这里算，两边画得一样。

use mw_mod_tether::{Down, Pod, Ride, MAX_CLIMBERS};
use mw_world::{coord, BlockPos, Coord};

use crate::FactoryState;

/// 画面上一段缆有多高，格。
pub const SEGMENT_TALL: u8 = 16;

/// 一根缆和缆上的爬升器。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TetherMark {
    /// 锚点上面那一格，缆从这里往上。
    pub base: [Coord; 3],
    /// 接到地面一共几段。
    pub segments: u8,
    /// 已经从轨道放下几段。
    pub lowered: u8,
    /// 装上的爬升器台数。
    pub climbers: u8,
    /// 装上的会车站数。
    pub stations: u8,
    /// 缆里穿了导电芯。
    pub core: bool,
    /// 缆顶接上了几段舱。
    pub dock: u8,
    /// 正往上送舱段的车，按位记。
    pub sections: u8,
    /// 吊着整环梁下行的车，按位记。
    pub girders: u8,
    /// 单程毫秒。
    pub total_ms: u32,
    /// 每台爬升器这一班走了多少毫秒，前一半上行后一半下行；在地面为 `None`。
    pub cars: [Option<u32>; MAX_CLIMBERS],
    /// 下行带着货的车，按位记。
    pub down: u8,
    /// 线上的车是不是在走。
    pub moving: bool,
}

impl TetherMark {
    /// 又过了 `ms` 毫秒：在走的往前走，最多走完这一班。
    pub fn after(mut self, ms: u32) -> Self {
        if self.moving {
            let end = self.total_ms.saturating_mul(2);
            for car in self.cars.iter_mut().flatten() {
                *car = car.saturating_add(ms).min(end);
            }
        }
        self
    }

    /// 缆下端和上端离 `base` 多高，格。缆从上往下放。
    pub fn cable(&self) -> [f64; 2] {
        let tall = f64::from(SEGMENT_TALL);
        let top = f64::from(self.segments) * tall;
        [top - f64::from(self.lowered) * tall, top]
    }

    /// 各座会车站离 `base` 多高，格：把缆等分。
    pub fn station_heights(&self) -> impl Iterator<Item = f64> + '_ {
        let lanes = u32::from(self.stations) + 1;
        let segments = u32::from(self.segments);
        (1..lanes).map(move |k| f64::from(segments * k / lanes * u32::from(SEGMENT_TALL)))
    }

    /// 走了 `gone` 毫秒的第 `car` 台车挂没挂货舱：上行装着，下行看带没带货。
    pub fn loaded(&self, car: usize, gone: u32) -> bool {
        (gone > 0 && gone < self.total_ms) || (gone >= self.total_ms && self.down >> car & 1 == 1)
    }

    /// 走了 `gone` 毫秒的那台车离 `base` 多高，格。
    pub fn height(&self, gone: u32) -> f64 {
        let total = self.total_ms.max(1);
        let gone = gone.min(total.saturating_mul(2));
        let share = if gone <= total {
            gone
        } else {
            total.saturating_mul(2) - gone
        };
        self.cable()[1] * f64::from(share) / f64::from(total)
    }
}

/// 哪几台车上的货合 `which`，按位记。
fn bits(cars: &[Option<Ride>; MAX_CLIMBERS], which: impl Fn(Ride) -> bool) -> u8 {
    let all = cars.iter().enumerate();
    all.fold(0, |bits, (n, c)| {
        bits | u8::from(c.is_some_and(&which)) << n
    })
}

impl FactoryState {
    /// 锚点在 `center` 水平 `radius` 格以内、放过缆的缆绳。
    pub fn tether_marks(&self, center: [Coord; 3], radius: i32) -> Vec<TetherMark> {
        let near = |p: BlockPos| {
            let off = |a: Coord, b: Coord| (a - b).abs() <= coord(radius);
            off(p.x, center[0]) && off(p.z, center[2])
        };
        let views = self.tether.views().filter(|(p, _)| near(*p));
        let ms = |v: u64| u32::try_from(v).unwrap_or(u32::MAX);
        views
            .filter(|(_, v)| v.lowered > 0)
            .map(|(p, v)| TetherMark {
                base: [p.x, p.y + 1, p.z],
                segments: v.segments.min(255) as u8,
                lowered: v.lowered.min(255) as u8,
                climbers: v.climbers,
                stations: v.stations,
                core: v.core,
                dock: v.dock,
                sections: bits(&v.cars, |r| r.pod == Pod::Dock),
                girders: bits(&v.cars, |r| {
                    r.pod == Pod::Assembly && r.back == Some(Down::Goods)
                }),
                total_ms: ms(v.one_way_ms),
                cars: v.cars.map(|c| c.map(|r| ms(r.ms))),
                down: bits(&v.cars, |r| r.back.is_some()),
                moving: v.stall.is_none(),
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cable_comes_down_from_above_and_the_cars_go_up_and_back() {
        let mark = TetherMark {
            base: [0, 65, 0],
            segments: 38,
            lowered: 2,
            climbers: 2,
            stations: 1,
            core: false,
            dock: 0,
            sections: 0,
            girders: 0,
            total_ms: 1_000,
            cars: [Some(0), Some(1_000), None],
            down: 0b10,
            moving: true,
        };
        assert_eq!(mark.cable(), [576., 608.]);
        assert_eq!(mark.station_heights().collect::<Vec<_>>(), [304.]);
        let later = mark.after(500).cars;
        assert_eq!(later, [Some(500), Some(1_500), None]);
        assert_eq!((mark.height(500), mark.height(1_500)), (304., 304.));
        assert!(mark.loaded(0, 500) && !mark.loaded(0, 1_500));
        assert!(mark.loaded(1, 1_500));
        assert_eq!(mark.height(mark.after(9_000).cars[0].unwrap_or(0)), 0.);
    }
}
