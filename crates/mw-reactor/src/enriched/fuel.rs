//! 富集燃料堆的燃料档位规格与整毫升燃耗表。

/// 单档富集燃料规格。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FuelSpec {
    /// 燃料名称。
    pub name: &'static str,
    /// 每毫升基础发电量（单位，不含增益）。
    pub units_per_ml: u64,
}

/// 四档富集燃料规格表（索引 `0..4`）。
pub const FUELS: [FuelSpec; 4] = [
    FuelSpec {
        name: "enriched_fuel_t1",
        units_per_ml: 600,
    },
    FuelSpec {
        name: "enriched_fuel_t2",
        units_per_ml: 1_800,
    },
    FuelSpec {
        name: "enriched_fuel_t3",
        units_per_ml: 5_400,
    },
    FuelSpec {
        name: "enriched_fuel_t4",
        units_per_ml: 16_200,
    },
];

pub(super) fn value(fuel: usize, booster: bool) -> u64 {
    let v = FUELS[fuel].units_per_ml;
    if booster {
        v * 3 / 2
    } else {
        v
    }
}

/// Whole milliliters over the interval. Runtime accounting keeps sub-unit
/// credits separately, so this rounded table must never debit actual tanks.
pub fn burn_table(fuel: usize, booster: bool, output: u64, seconds: u64) -> (u64, u64, u64) {
    if fuel >= FUELS.len() {
        return (0, 0, 0);
    }
    let energy = u128::from(output) * u128::from(seconds);
    let fuel = energy / u128::from(value(fuel, booster));
    (
        crate::bounded(fuel),
        crate::bounded(energy / 100),
        if booster {
            crate::bounded(fuel / 10)
        } else {
            0
        },
    )
}
