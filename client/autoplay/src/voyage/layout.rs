//! 远行舱、钻机与货运发射台的部件布局规划及五档燃料支付方案。
//!
//! 部件布局与燃料换算与 `crates/mw-voyage` 保持一致；所有偏移和世界坐标统一使用 64 位 [`Coord`] 与 [`BlockPos`]。

use super::{
    VOYAGE_CARGO_CONSOLE, VOYAGE_CONSOLE, VOYAGE_DRILL, VOYAGE_HULL, VOYAGE_MAST, VOYAGE_NOSE,
    VOYAGE_PAD, VOYAGE_POD, VOYAGE_RAIL, VOYAGE_STRUT, VOYAGE_TANK,
};
use mw_world::{BlockPos, Coord};

/// 远行燃料键，按扣除优先级排列（与 `mw_voyage::capsule::FUELS` 一致）。
pub const FAR_FUELS: [&str; 5] = [
    "ion_cell_xenon",
    "ion_cell_krypton",
    "fuel_cell",
    "coke",
    "coal",
];

/// 单支整装燃料提供的航行份数，顺序同 [`FAR_FUELS`] 前三项。
pub const FAR_CELL_UNITS: [u64; 3] = [160, 80, 40];

/// 单个远行结构部件的规划摆放结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VoyagePlacement {
    /// 方块/物品键（不带 `base:` 前缀）。
    pub item: &'static str,
    /// 64 位世界坐标。
    pub pos: BlockPos,
}

/// 燃料支付方案：焦炭每件折合 2 份燃料，煤每件折合 1 份燃料。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FuelLoad {
    /// 使用的焦炭数量。
    pub coke: u32,
    /// 使用的煤数量。
    pub coal: u32,
}

impl FuelLoad {
    /// 本方案提供的总燃料份数。
    pub const fn units(self) -> u64 {
        (self.coke as u64) * 2 + (self.coal as u64)
    }
}

/// 五档燃料支付方案，顺序同 [`FAR_FUELS`]。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FuelBill {
    /// 各项燃料扣除数量。
    pub counts: [u32; 5],
}

impl FuelBill {
    /// 本账单提供的总燃料份数。
    pub const fn units(self) -> u64 {
        (self.counts[0] as u64) * FAR_CELL_UNITS[0]
            + (self.counts[1] as u64) * FAR_CELL_UNITS[1]
            + (self.counts[2] as u64) * FAR_CELL_UNITS[2]
            + (self.counts[3] as u64) * 2
            + (self.counts[4] as u64)
    }
}

/// 计算五档燃料库存合计提供的燃料份数。
pub const fn total_fuel_units(have: [u32; 5]) -> u64 {
    FuelBill { counts: have }.units()
}

/// 按服务端同款优先级凑足 `need` 份燃料：整支（大罐优先），再焦炭、煤；
/// 零头不够时多用一支顶得住的最小整支。不够返回 `None`。
pub fn plan_voyage_fuel(need: u64, have: [u32; 5]) -> Option<FuelBill> {
    let mut counts = [0u32; 5];
    let mut rest = need;
    for (i, units) in FAR_CELL_UNITS.into_iter().enumerate() {
        counts[i] = u64::from(have[i]).min(rest / units) as u32;
        rest -= u64::from(counts[i]) * units;
    }
    if let Some(solid) = plan_fuel_load(rest, have[3], have[4]) {
        counts[3] = solid.coke;
        counts[4] = solid.coal;
        return Some(FuelBill { counts });
    }
    let extra = (0..FAR_CELL_UNITS.len())
        .rev()
        .find(|&i| have[i] > counts[i] && FAR_CELL_UNITS[i] >= rest)?;
    counts[extra] += 1;
    Some(FuelBill { counts })
}

/// 凑足 `need` 份燃料的方案：先用焦炭再用煤，不够时返回 `None`。
pub fn plan_fuel_load(need: u64, coke: u32, coal: u32) -> Option<FuelLoad> {
    let use_coke = u64::from(coke).min(need / 2);
    let mut rest = need - use_coke * 2;
    let use_coal = u64::from(coal).min(rest);
    rest -= use_coal;
    let extra = u64::from(rest > 0 && u64::from(coke) > use_coke && rest <= 2);
    if rest > extra * 2 {
        return None;
    }
    Some(FuelLoad {
        coke: (use_coke + extra) as u32,
        coal: use_coal as u32,
    })
}

/// 规划位于 `console` 的二级远行舱全套部件坐标（含 3×3 坪、8 燃料罐、舱体、舱鼻与控制台）。
pub fn plan_capsule_layout(console: BlockPos) -> Vec<VoyagePlacement> {
    let mut out = Vec::with_capacity(20);
    for dx in -1 as Coord..=1 {
        for dz in -1 as Coord..=1 {
            out.push(VoyagePlacement {
                item: VOYAGE_PAD,
                pos: BlockPos::new(console.x + dx, console.y - 1, console.z + dz),
            });
        }
    }
    out.push(VoyagePlacement {
        item: VOYAGE_CONSOLE,
        pos: console,
    });
    for dx in [-1 as Coord, 1] {
        for dz in [-1 as Coord, 1] {
            for dy in [0 as Coord, 1] {
                out.push(VoyagePlacement {
                    item: VOYAGE_TANK,
                    pos: BlockPos::new(console.x + dx, console.y + dy, console.z + dz),
                });
            }
        }
    }
    out.push(VoyagePlacement {
        item: VOYAGE_HULL,
        pos: BlockPos::new(console.x, console.y + 1, console.z),
    });
    out.push(VoyagePlacement {
        item: VOYAGE_NOSE,
        pos: BlockPos::new(console.x, console.y + 2, console.z),
    });
    out
}

/// 规划立在矿石露头 `outcrop` 上的外域钻机部件坐标（不含露头本身）。
pub fn plan_drill_layout(outcrop: BlockPos) -> Vec<VoyagePlacement> {
    let mut out = vec![
        VoyagePlacement {
            item: VOYAGE_DRILL,
            pos: BlockPos::new(outcrop.x, outcrop.y + 1, outcrop.z),
        },
        VoyagePlacement {
            item: VOYAGE_MAST,
            pos: BlockPos::new(outcrop.x, outcrop.y + 2, outcrop.z),
        },
        VoyagePlacement {
            item: VOYAGE_MAST,
            pos: BlockPos::new(outcrop.x, outcrop.y + 3, outcrop.z),
        },
    ];
    for [dx, dz] in [[1 as Coord, 0], [-1, 0], [0, 1], [0, -1]] {
        out.push(VoyagePlacement {
            item: VOYAGE_STRUT,
            pos: BlockPos::new(outcrop.x + dx, outcrop.y + 1, outcrop.z + dz),
        });
    }
    out
}

/// 规划位于 `cargo_console` 的外域货运发射台全套部件坐标（含控制台）。
pub fn plan_cargo_port_layout(cargo_console: BlockPos) -> Vec<VoyagePlacement> {
    let mut out = Vec::with_capacity(23);
    for dx in -1 as Coord..=1 {
        for dz in -1 as Coord..=1 {
            out.push(VoyagePlacement {
                item: VOYAGE_PAD,
                pos: BlockPos::new(
                    cargo_console.x + dx,
                    cargo_console.y - 1,
                    cargo_console.z + dz,
                ),
            });
        }
    }
    out.push(VoyagePlacement {
        item: VOYAGE_CARGO_CONSOLE,
        pos: cargo_console,
    });
    for dx in [-1 as Coord, 1] {
        for dz in [-1 as Coord, 1] {
            for dy in 0 as Coord..3 {
                out.push(VoyagePlacement {
                    item: VOYAGE_RAIL,
                    pos: BlockPos::new(
                        cargo_console.x + dx,
                        cargo_console.y + dy,
                        cargo_console.z + dz,
                    ),
                });
            }
        }
    }
    out.push(VoyagePlacement {
        item: VOYAGE_POD,
        pos: BlockPos::new(cargo_console.x, cargo_console.y + 1, cargo_console.z),
    });
    out
}

/// 统计远行结构清单中每种部件的所需数量（保序聚合）。
pub fn summarize_parts(layout: &[VoyagePlacement]) -> Vec<(&'static str, u32)> {
    let mut counts: Vec<(&'static str, u32)> = Vec::new();
    for p in layout {
        match counts.iter_mut().find(|(k, _)| *k == p.item) {
            Some((_, n)) => *n += 1,
            None => counts.push((p.item, 1)),
        }
    }
    counts
}
