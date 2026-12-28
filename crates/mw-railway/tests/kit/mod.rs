//! 测试台：内存里的车站库存和几种线路。
#![allow(dead_code)]

use std::collections::BTreeMap;

use mw_railway::{Cargo, Equipment, Pos, Rail, Railway, Rules, StationIo, Wagon};

pub const ORE: u32 = 1;
pub const FOOD: u32 = 2;
pub const COAL: u32 = 3;
pub const ASH: u32 = 4;
pub const STEAM: u32 = 10;
pub const DIESEL_LOCO: u32 = 11;
pub const ELECTRIC: u32 = 12;
pub const BULK: u32 = 20;
pub const COLD: u32 = 22;
pub const WATER: u32 = 1;
pub const DIESEL: u32 = 2;

pub const RULES: Rules = Rules {
    locos: [STEAM, DIESEL_LOCO, ELECTRIC],
    wagons: [BULK, 21, COLD, 23, 24],
    coal: COAL,
    ash: ASH,
    water: WATER,
    diesel: DIESEL,
};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Yard {
    pub input: BTreeMap<(Pos, Cargo), u64>,
    pub output: BTreeMap<(Pos, Cargo), u64>,
}

impl Yard {
    pub fn give(&mut self, at: Pos, item: u32, n: u64) {
        *self.input.entry((at, Cargo::Item(item))).or_default() += n;
    }

    pub fn pour(&mut self, at: Pos, fluid: u32, n: u64) {
        *self.input.entry((at, Cargo::Fluid(fluid))).or_default() += n;
    }

    pub fn got(&self, at: Pos, item: u32) -> u64 {
        *self.output.get(&(at, Cargo::Item(item))).unwrap_or(&0)
    }

    /// 一台蒸汽机车、几节车和够跑很多趟的煤水。
    pub fn steam_train(&mut self, at: Pos, wagon: u32, cars: u64) {
        self.give(at, STEAM, 1);
        self.give(at, wagon, cars);
    }

    pub fn fuel(&mut self, at: Pos) {
        self.give(at, COAL, 500);
        self.pour(at, WATER, 100_000);
    }
}

impl StationIo for Yard {
    fn stock(&mut self, station: Pos) -> Vec<(Cargo, u64)> {
        let here = self.input.range((station, Cargo::Item(0))..);
        here.take_while(|(k, _)| k.0 == station)
            .filter(|(_, &n)| n > 0)
            .map(|(k, &n)| (k.1, n))
            .collect()
    }

    fn take(&mut self, station: Pos, cargo: Cargo, n: u64) -> u64 {
        let have = self.input.entry((station, cargo)).or_default();
        let got = n.min(*have);
        *have -= got;
        got
    }

    fn arrived(&mut self, station: Pos, cargo: Cargo) -> u64 {
        *self.output.get(&(station, cargo)).unwrap_or(&0)
    }

    fn put(&mut self, station: Pos, cargo: Cargo, n: u64) -> u64 {
        *self.output.entry((station, cargo)).or_default() += n;
        n
    }

    fn class(&self, item: u32) -> Wagon {
        if item == FOOD {
            Wagon::Cold
        } else if item == ORE || item == COAL || item == ASH {
            Wagon::Bulk
        } else {
            Wagon::Container
        }
    }
}

pub const BEDDED: Rail = Rail {
    signal: false,
    siding: false,
    wired: false,
    bedded: true,
};
pub const SIGNAL: Rail = Rail {
    signal: true,
    ..BEDDED
};
pub const SIDING: Rail = Rail {
    siding: true,
    ..BEDDED
};

/// 沿 x 铺一段道砟轨。
pub fn lay(r: &mut Railway, x: std::ops::RangeInclusive<i64>, z: i64) {
    for x in x {
        r.set_rail([x, 0, z], BEDDED);
    }
}

/// 在 `x` 处的轨北边放一座车站，带装卸散货的设备。
pub fn station(r: &mut Railway, x: i64, z: i64, line: u16) -> Pos {
    let at = [x, 0, z - 1];
    r.add_station(at);
    assert!(r.set_line(at, line));
    r.add_equipment([x + 1, 0, z - 2], Equipment::Chute);
    r.add_equipment([x - 1, 0, z - 2], Equipment::Tippler);
    at
}

/// 按秒推进。
pub fn run(r: &mut Railway, yard: &mut Yard, seconds: u64) {
    for _ in 0..seconds {
        r.advance(1000, yard);
    }
}
