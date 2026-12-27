//! 远行舱：搭法、能去哪里、烧多少燃料。
//!
//! 远行舱是用部件搭起来的：3×3 的坪，正中是控制台，头顶舱体和舱鼻，四角两层燃料罐。
//! 控制台以外的部件不区分朝向。舱级、区域通行和航段燃料沿用 `mw_gates` 的规则。

pub use crate::ships::{Ship, SHIPS};

/// 发射坪。
pub const PAD: &str = "base:voyage_pad";
/// 二级远行舱控制台：右键起航。
pub const CONSOLE: &str = "base:voyage_console";
/// 一级远行舱控制台，去近外域。
pub const CONSOLE_NEAR: &str = "base:voyage_console_near";
/// 三级远行舱控制台，去深外域。
pub const CONSOLE_DEEP: &str = "base:voyage_console_deep";
/// 浮礁远行舱控制台。
pub const CONSOLE_REEF: &str = "base:voyage_console_reef";
/// 燃料罐。
pub const TANK: &str = "base:voyage_tank";
/// 舱体。
pub const HULL: &str = "base:voyage_hull";
/// 舱鼻。
pub const NOSE: &str = "base:voyage_nose";
/// 外域的返航信标：系统放下，挖不掉，右键回家。
pub const BEACON: &str = "base:voyage_beacon";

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

/// 出发和发射时认的燃料键；[`pay`] 的库存和账单都按这个顺序。
pub const FUELS: [&str; 5] = [
    "ion_cell_xenon",
    "ion_cell_krypton",
    "fuel_cell",
    "coke",
    "coal",
];

/// 一支航段燃料顶多少份：正好是一个空载航段。
pub const CELL_UNITS: u64 = 40;

/// 整支装填的燃料各顶几份，顺序同 [`FUELS`] 前三项：氙离子罐、氪离子罐、航段燃料。
pub const CELLS: [u64; 3] = [4 * CELL_UNITS, 2 * CELL_UNITS, CELL_UNITS];

/// 凑 `need` 份燃料。整支的先用（大罐优先），零头烧焦炭（2 份）和煤（1 份）；
/// 零头凑不齐时多用一支顶得住的最小整支。返回各种燃料扣几个（顺序同 [`FUELS`]），不够返回 `None`。
pub fn pay(need: u64, have: [u32; 5]) -> Option<[u32; 5]> {
    let mut bill = [0; 5];
    let mut rest = need;
    for (i, units) in CELLS.into_iter().enumerate() {
        bill[i] = u64::from(have[i]).min(rest / units) as u32;
        rest -= u64::from(bill[i]) * units;
    }
    if let Some((coke, coal)) = pay_solid(rest, have[3], have[4]) {
        (bill[3], bill[4]) = (coke, coal);
        return Some(bill);
    }
    let extra = (0..CELLS.len())
        .rev()
        .find(|&i| have[i] > bill[i] && CELLS[i] >= rest)?;
    bill[extra] += 1;
    Some(bill)
}

/// 只用焦炭和煤凑，先用焦炭。返回 (焦炭, 煤)。
fn pay_solid(need: u64, coke: u32, coal: u32) -> Option<(u32, u32)> {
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
            "high_energy_fuel" | "fuel_cell" | "ion_cell_krypton" | "ion_cell_xenon" => {
                Some(Self::HighEnergy)
            }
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
/// - `fuel_cell`：[`CELL_UNITS`] 份（[`FuelTier::HighEnergy`]）
/// - `ion_cell_krypton`、`ion_cell_xenon`：2 倍、4 倍航段燃料
/// - `star_core_fuel`：32 份（[`FuelTier::StarCore`]）
pub fn fuel_value_units(item_key: &str) -> Option<u64> {
    match strip_base_prefix(item_key) {
        "coal" => Some(1),
        "coke" => Some(2),
        "high_energy_fuel" => Some(8),
        "fuel_cell" => Some(CELL_UNITS),
        "ion_cell_krypton" => Some(CELLS[1]),
        "ion_cell_xenon" => Some(CELLS[0]),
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

    #[test]
    fn coke_first_then_coal() {
        assert_eq!(pay(160, [0, 0, 0, 100, 0]), Some([0, 0, 0, 80, 0]));
        assert_eq!(pay(160, [0, 0, 0, 10, 200]), Some([0, 0, 0, 10, 140]));
        assert_eq!(pay(5, [0, 0, 0, 3, 0]), Some([0, 0, 0, 3, 0]));
        assert_eq!(pay(160, [0, 0, 0, 79, 1]), None);
    }

    /// 整支先用；载货的零头烧焦炭，焦炭和煤不够时多用一支。
    #[test]
    fn cells_cover_whole_segments_first() {
        assert_eq!(pay(160, [0, 0, 9, 100, 0]), Some([0, 0, 4, 0, 0]));
        assert_eq!(pay(160, [0, 0, 1, 60, 0]), Some([0, 0, 1, 60, 0]));
        assert_eq!(pay(140, [0, 0, 9, 100, 0]), Some([0, 0, 3, 10, 0]));
        assert_eq!(pay(140, [0, 0, 4, 0, 0]), Some([0, 0, 4, 0, 0]));
        assert_eq!(pay(160, [0, 0, 3, 0, 0]), None);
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

    #[test]
    fn ion_cells_cover_several_legs() {
        assert_eq!(pay(160, [1, 5, 5, 0, 0]), Some([1, 0, 0, 0, 0]));
        assert_eq!(pay(140, [0, 1, 1, 100, 0]), Some([0, 1, 1, 10, 0]));
        assert_eq!(pay(100, [1, 0, 0, 0, 0]), Some([1, 0, 0, 0, 0]));
        assert_eq!(pay(200, [0, 1, 0, 0, 0]), None);
    }
}
