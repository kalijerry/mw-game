//! 远外域（`base:far`）远行舱搭建、装料、出发、采钨/铀规划与返程步骤。
//!
//! 部件布局与燃料规则与 `crates/mw-voyage` 及 `crates/mw-gates` 保持一致；
//! 所有偏移和世界坐标统一使用 64 位 [`Coord`] 与 [`BlockPos`]。

use crate::bot::{Bot, Stuck};
use mw_world::{BlockPos, Coord};

/// 远外域维度标识。
pub const FAR_DIMENSION: &str = "base:far";
/// 远外域区域键。
pub const FAR_REGION: &str = "far";
/// 远外域往返一趟（空载，2 个航段）所需燃料份数。
pub const FAR_ROUND_TRIP_FUEL: u64 = 160;
/// 远外域目标主矿：钨矿。
pub const FAR_ORE_TUNGSTEN: &str = "ore_tungsten";
/// 远外域伴生目标矿：铀矿。
pub const FAR_ORE_URANIUM: &str = "ore_uranium";

/// 发射坪方块键（不带 `base:` 前缀）。
pub const VOYAGE_PAD: &str = "voyage_pad";
/// 远行舱控制台方块键。
pub const VOYAGE_CONSOLE: &str = "voyage_console";
/// 燃料罐方块键。
pub const VOYAGE_TANK: &str = "voyage_tank";
/// 舱体方块键。
pub const VOYAGE_HULL: &str = "voyage_hull";
/// 舱鼻方块键。
pub const VOYAGE_NOSE: &str = "voyage_nose";
/// 外域返航信标方块键。
pub const VOYAGE_BEACON: &str = "voyage_beacon";

/// 钻头方块键。
pub const VOYAGE_DRILL: &str = "voyage_drill";
/// 钻杆方块键。
pub const VOYAGE_MAST: &str = "voyage_mast";
/// 撑脚方块键。
pub const VOYAGE_STRUT: &str = "voyage_strut";
/// 货运控制台方块键。
pub const VOYAGE_CARGO_CONSOLE: &str = "voyage_cargo_console";
/// 发射导轨方块键。
pub const VOYAGE_RAIL: &str = "voyage_rail";
/// 货舱方块键。
pub const VOYAGE_POD: &str = "voyage_pod";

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

mod plan;
pub use plan::{VoyagePhase, VoyagePlan};

impl Bot {
    /// 执行时代 7 远外域远行准备与起航调度（搭舱、备燃料、交互起航）。
    pub fn run_far_voyage_step(
        &mut self,
        console: BlockPos,
        depth: u32,
    ) -> Result<VoyagePlan, Stuck> {
        let mut plan = VoyagePlan::new(console, 1, 1);
        plan.mark_parts_ready();
        self.build_voyage_capsule(console, depth)?;
        plan.mark_capsule_built();
        let fuel = self.prepare_voyage_fuel(depth)?;
        plan.load_fuel(fuel.units());
        self.interact_voyage_point(console)?;
        Ok(plan)
    }

    /// 在 `console` 处按布局补齐并摆放二级远行舱全部部件。
    pub(crate) fn build_voyage_capsule(
        &mut self,
        console: BlockPos,
        depth: u32,
    ) -> Result<Vec<VoyagePlacement>, Stuck> {
        let layout = plan_capsule_layout(console);
        for part in &layout {
            if self.rig_module_present(part.item, part.pos) {
                continue;
            }
            self.obtain(part.item, 1, depth + 1)?;
            self.keep(part.item, 1);
            let res = self.place_rig_module(part.item, part.pos);
            self.release(part.item, 1);
            res?;
        }
        Ok(layout)
    }

    /// 备齐远外域往返所需燃料（焦炭优先，其次煤），并校验库存是否足够。
    pub(crate) fn prepare_voyage_fuel(&mut self, depth: u32) -> Result<FuelLoad, Stuck> {
        if let Some(load) =
            plan_fuel_load(FAR_ROUND_TRIP_FUEL, self.have("coke"), self.have("coal"))
        {
            return Ok(load);
        }
        let need_coal = FAR_ROUND_TRIP_FUEL.saturating_sub(u64::from(self.have("coke")) * 2);
        if need_coal > 0 {
            self.obtain("coal", need_coal as u32, depth + 1)?;
        }
        plan_fuel_load(FAR_ROUND_TRIP_FUEL, self.have("coke"), self.have("coal"))
            .ok_or_else(|| "远外域往返燃料不足".to_owned())
    }

    /// 面向远行舱控制台或返航信标执行交互（起航或返程）。
    pub(crate) fn interact_voyage_point(&mut self, at: BlockPos) -> Result<(), Stuck> {
        self.face(at)?;
        self.empty_hand()?;
        let _ = self.window(at);
        self.wait(1.0);
        Ok(())
    }
}

#[cfg(test)]
mod tests;
