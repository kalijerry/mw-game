//! 目的地表：每个远行舱型去哪里。开新目的地只改这张表。

use crate::capsule::{CONSOLE, CONSOLE_DEEP, CONSOLE_NEAR, CONSOLE_REEF};
use mw_gates::world_region_access::round_trip_fuel;
use mw_worldgen::world_region_environments::{Pressure, RegionEnv, Temp};
use mw_worldgen::{Palette, WorldGen};

/// 一个远行目的地，连同去它的舱型。开一个新目的地就是在 [`SHIPS`] 里加一行，
/// 再登记它的控制台方块和配方；维度挂载、地形、燃料和货运都从这张表读。
#[derive(Clone, Copy, Debug)]
pub struct Ship {
    /// 控制台方块名。
    pub console: &'static str,
    /// 舱级，决定能去通行等级多高的区域。
    pub level: u8,
    /// 目的区域名。
    pub region: &'static str,
    /// 单程航段数，决定燃料和货舱飞行时间。
    pub segments: u32,
    /// 目的维度。
    pub dimension: &'static str,
    /// 目的维度的地形预设名，记进存档。
    pub preset: &'static str,
    /// 按种子造目的维度的地形。
    pub world: fn(i64, Palette) -> Result<WorldGen, String>,
    /// 那里的环境，决定防护服额度掉多快、设备要什么适配件。
    pub env: RegionEnv,
    /// 那里的货运发射台运回来的矿；没有货运的目的地填 `None`。
    pub ore: Option<&'static str>,
}

/// 全部舱型。
pub const SHIPS: [Ship; 4] = [
    Ship {
        console: CONSOLE_NEAR,
        level: 1,
        region: "near",
        segments: 1,
        dimension: crate::far::NEAR_DIMENSION,
        preset: crate::far::NEAR_PRESET,
        world: crate::far::near_world,
        env: RegionEnv {
            temp: Temp::Cold,
            pressure: Pressure::Thin,
            radiation: 0,
        },
        ore: Some("ore_titanium"),
    },
    Ship {
        console: CONSOLE,
        level: 2,
        region: "far",
        segments: 2,
        dimension: crate::far::FAR_DIMENSION,
        preset: crate::far::FAR_PRESET,
        world: crate::far::far_world,
        env: RegionEnv {
            temp: Temp::Hot,
            pressure: Pressure::None,
            radiation: 1,
        },
        ore: Some("ore_tungsten"),
    },
    Ship {
        console: CONSOLE_DEEP,
        level: 3,
        region: "deep",
        segments: 3,
        dimension: crate::far::DEEP_DIMENSION,
        preset: crate::far::DEEP_PRESET,
        world: crate::far::deep_world,
        env: RegionEnv {
            temp: Temp::Cold,
            pressure: Pressure::None,
            radiation: 3,
        },
        ore: Some("ore_iridium"),
    },
    Ship {
        console: CONSOLE_REEF,
        level: 2,
        region: "reef",
        segments: 2,
        dimension: crate::reef::DIMENSION,
        preset: crate::reef::PRESET,
        world: crate::reef::reef_world,
        env: RegionEnv {
            temp: Temp::Cold,
            pressure: Pressure::Thin,
            radiation: 1,
        },
        ore: None,
    },
];

impl Ship {
    /// 控制台对应的舱型。
    pub fn of_console(name: &str) -> Option<Ship> {
        SHIPS.into_iter().find(|s| s.console == name)
    }

    /// 地形预设名对应的舱型。
    pub fn of_preset(preset: &str) -> Option<Ship> {
        SHIPS.into_iter().find(|s| s.preset == preset)
    }

    /// 维度对应的舱型。
    pub fn of_dimension(dimension: &str) -> Option<Ship> {
        SHIPS.into_iter().find(|s| s.dimension == dimension)
    }

    /// 往返一趟（不带货）的燃料份数，出发时一次付清，返航不再收。
    pub fn fuel(&self) -> u64 {
        let (out, back) = round_trip_fuel(self.segments, 0);
        out + back
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 表里每一行都过得了通行检查，控制台、维度和预设互不重复。
    #[test]
    fn every_destination_is_reachable_and_distinct() {
        for (i, ship) in SHIPS.iter().enumerate() {
            if let Some(travel) = mw_gates::world_region_access::try_travel(ship.level, ship.region)
            {
                assert!(travel.is_ok(), "{}", ship.region);
            }
            assert!(ship.segments > 0 && ship.env.radiation <= 3);
            for other in &SHIPS[i + 1..] {
                assert_ne!(ship.console, other.console);
                assert_ne!(ship.dimension, other.dimension);
                assert_ne!(ship.preset, other.preset);
            }
        }
    }
}
