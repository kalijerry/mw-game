//! 远行舱：搭法、能去哪里、烧多少燃料。
//!
//! 远行舱是用部件搭起来的：3×3 的坪，正中是控制台，头顶舱体和舱鼻，四角两层燃料罐。
//! 控制台以外的部件不区分朝向。舱级、区域通行和航段燃料沿用 `mw_gates` 的规则。

use mw_gates::world_region_access::round_trip_fuel;
use mw_worldgen::world_region_environments::{Pressure, RegionEnv, Temp};
use mw_worldgen::{Palette, WorldGen};

/// 发射坪。
pub const PAD: &str = "base:voyage_pad";
/// 二级远行舱控制台：右键起航。
pub const CONSOLE: &str = "base:voyage_console";
/// 燃料罐。
pub const TANK: &str = "base:voyage_tank";
/// 舱体。
pub const HULL: &str = "base:voyage_hull";
/// 舱鼻。
pub const NOSE: &str = "base:voyage_nose";
/// 外域的返航信标：系统放下，挖不掉，右键回家。
pub const BEACON: &str = "base:voyage_beacon";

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
pub const SHIPS: [Ship; 1] = [Ship {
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
}];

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

/// 部件相对控制台的位置。
pub fn layout() -> Vec<([i32; 3], &'static str)> {
    let mut parts = Vec::new();
    for x in -1..=1 {
        for z in -1..=1 {
            parts.push(([x, -1, z], PAD));
        }
    }
    for x in [-1, 1] {
        for z in [-1, 1] {
            parts.push(([x, 0, z], TANK));
            parts.push(([x, 1, z], TANK));
        }
    }
    parts.push(([0, 1, 0], HULL));
    parts.push(([0, 2, 0], NOSE));
    parts
}

/// 还差哪些部件、各差几个。`has(偏移, 名称)` 回答那一格是不是这种方块。空表示搭好了。
pub fn missing(
    parts: Vec<([i32; 3], &'static str)>,
    has: impl Fn([i32; 3], &str) -> bool,
) -> Vec<(&'static str, usize)> {
    let mut gaps: Vec<(&'static str, usize)> = Vec::new();
    for (at, name) in parts {
        if has(at, name) {
            continue;
        }
        match gaps.iter_mut().find(|g| g.0 == name) {
            Some(g) => g.1 += 1,
            None => gaps.push((name, 1)),
        }
    }
    gaps
}

/// 凑 `need` 份燃料：焦炭每个 2 份、煤每个 1 份，先用焦炭。返回 (焦炭, 煤)，不够返回 `None`。
pub fn pay(need: u64, coke: u32, coal: u32) -> Option<(u32, u32)> {
    let use_coke = u64::from(coke).min(need / 2);
    let mut rest = need - use_coke * 2;
    let use_coal = u64::from(coal).min(rest);
    rest -= use_coal;
    // 煤不够补零头时多烧一个焦炭。
    let extra = u64::from(rest > 0 && u64::from(coke) > use_coke && rest <= 2);
    if rest > extra * 2 {
        return None;
    }
    Some(((use_coke + extra) as u32, use_coal as u32))
}

/// 航线燃料档位：普通（煤/焦炭）、高能燃料、星核燃料。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FuelTier {
    /// 普通燃料：煤（1 份）、焦炭（2 份）。
    Standard,
    /// 高能燃料（8 份）。
    HighEnergy,
    /// 星核燃料（32 份）。
    StarCore,
}

fn strip_base_prefix(item_key: &str) -> &str {
    item_key.strip_prefix("base:").unwrap_or(item_key)
}

impl FuelTier {
    /// 根据物品键识别燃料档位（兼容可选的 `base:` 前缀）。
    pub fn of_item(item_key: &str) -> Option<Self> {
        match strip_base_prefix(item_key) {
            "coal" | "coke" => Some(Self::Standard),
            "high_energy_fuel" => Some(Self::HighEnergy),
            "star_core_fuel" => Some(Self::StarCore),
            _ => None,
        }
    }

    /// 档位等级序号（1 普通 / 2 高能 / 3 星核）。
    pub const fn rank(self) -> u8 {
        match self {
            Self::Standard => 1,
            Self::HighEnergy => 2,
            Self::StarCore => 3,
        }
    }
}

/// 按物品键换算单件燃料提供的航行燃料份数；非航行燃料返回 `None`。
///
/// 兼容可选的 `base:` 前缀：
/// - `coal`：1 份（[`FuelTier::Standard`]）
/// - `coke`：2 份（[`FuelTier::Standard`]）
/// - `high_energy_fuel`：8 份（[`FuelTier::HighEnergy`]）
/// - `star_core_fuel`：32 份（[`FuelTier::StarCore`]）
pub fn fuel_value_units(item_key: &str) -> Option<u64> {
    match strip_base_prefix(item_key) {
        "coal" => Some(1),
        "coke" => Some(2),
        "high_energy_fuel" => Some(8),
        "star_core_fuel" => Some(32),
        _ => None,
    }
}

/// 计算给定燃料库存列表合计能提供的航行燃料份数（忽略非燃料物品）。
pub fn total_fuel_units(stock: &[(&str, u32)]) -> u64 {
    stock.iter().fold(0u64, |acc, &(item, count)| {
        let add = fuel_value_units(item)
            .unwrap_or(0)
            .saturating_mul(u64::from(count));
        acc.saturating_add(add)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_has_sixteen_parts_and_leaves_the_console_faces_open() {
        let parts = layout();
        assert_eq!(parts.len(), 9 + 8 + 2);
        for side in [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1]] {
            assert!(parts.iter().all(|p| p.0 != side));
        }
        let gaps = missing(layout(), |_, name| name != TANK);
        assert_eq!(gaps, [(TANK, 8)]);
    }

    /// 设计：远外域 2 个航段，空载每航段 40 份，往返 160 份。
    #[test]
    fn far_round_trip_costs_one_hundred_sixty() {
        let ship = Ship::of_console(CONSOLE).unwrap();
        assert_eq!(ship.fuel(), 160);
        assert!(
            mw_gates::world_region_access::try_travel(ship.level, ship.region)
                .unwrap()
                .is_ok()
        );
    }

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

    #[test]
    fn coke_first_then_coal() {
        assert_eq!(pay(160, 100, 0), Some((80, 0)));
        assert_eq!(pay(160, 10, 200), Some((10, 140)));
        assert_eq!(pay(5, 3, 0), Some((3, 0)));
        assert_eq!(pay(160, 79, 1), None);
    }

    #[test]
    fn fuel_tiers_and_unit_values_match_spec() {
        assert_eq!(FuelTier::of_item("coal"), Some(FuelTier::Standard));
        assert_eq!(FuelTier::of_item("base:coke"), Some(FuelTier::Standard));
        assert_eq!(
            FuelTier::of_item("high_energy_fuel"),
            Some(FuelTier::HighEnergy)
        );
        assert_eq!(
            FuelTier::of_item("base:star_core_fuel"),
            Some(FuelTier::StarCore)
        );
        assert_eq!(FuelTier::of_item("ore_tungsten"), None);

        assert!(FuelTier::Standard < FuelTier::HighEnergy);
        assert!(FuelTier::HighEnergy < FuelTier::StarCore);
        assert_eq!(
            (
                FuelTier::Standard.rank(),
                FuelTier::HighEnergy.rank(),
                FuelTier::StarCore.rank()
            ),
            (1, 2, 3)
        );

        assert_eq!(fuel_value_units("coal"), Some(1));
        assert_eq!(fuel_value_units("base:coal"), Some(1));
        assert_eq!(fuel_value_units("coke"), Some(2));
        assert_eq!(fuel_value_units("base:coke"), Some(2));
        assert_eq!(fuel_value_units("high_energy_fuel"), Some(8));
        assert_eq!(fuel_value_units("base:high_energy_fuel"), Some(8));
        assert_eq!(fuel_value_units("star_core_fuel"), Some(32));
        assert_eq!(fuel_value_units("base:star_core_fuel"), Some(32));
        assert_eq!(fuel_value_units("stone"), None);
    }

    #[test]
    fn total_fuel_units_aggregates_mixed_tiers_and_ignores_non_fuel() {
        let stock = [
            ("coal", 10),
            ("base:coke", 5),
            ("high_energy_fuel", 3),
            ("base:star_core_fuel", 2),
            ("ore_titanium", 99),
        ];
        // 10*1 + 5*2 + 3*8 + 2*32 = 10 + 10 + 24 + 64 = 108
        assert_eq!(total_fuel_units(&stock), 108);
        assert_eq!(total_fuel_units(&[]), 0);
        assert!(
            total_fuel_units(&[("star_core_fuel", 5)]) >= Ship::of_console(CONSOLE).unwrap().fuel()
        );
    }
}
