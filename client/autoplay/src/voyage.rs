//! 远外域（`base:far`）远行舱搭建、装料、出发、采钨/铀规划与返程步骤。
//!
//! 部件布局与燃料规则与 `crates/mw-voyage` 及 `crates/mw-gates` 保持一致；
//! 所有偏移和世界坐标统一使用 64 位 [`Coord`] 与 [`BlockPos`]。

use crate::bot::{Bot, Stuck};
use mw_world::BlockPos;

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

mod far_mine;
mod layout;
mod plan;
mod travel;

pub use layout::{
    plan_capsule_layout, plan_cargo_port_layout, plan_drill_layout, plan_fuel_load,
    plan_voyage_fuel, summarize_parts, total_fuel_units, FuelBill, FuelLoad, VoyagePlacement,
    FAR_CELL_UNITS, FAR_FUELS,
};
pub use plan::{VoyagePhase, VoyagePlan};
pub use travel::block_matches_key;

impl Bot {
    /// 执行时代 7 远外域远行准备、起航与采矿调度（搭舱、备燃料、发使用命令起航、等切维度、采钨/铀）。
    pub fn run_far_voyage_step(
        &mut self,
        console: BlockPos,
        depth: u32,
    ) -> Result<VoyagePlan, Stuck> {
        let mut plan = VoyagePlan::new(console, 1, 1);
        plan.mark_parts_ready();
        if self.game.active_dimension().as_str() != FAR_DIMENSION {
            self.build_voyage_capsule(console, depth)?;
            plan.mark_capsule_built();
            let bill = self.prepare_voyage_fuel(depth)?;
            plan.load_fuel(bill.units());
            self.interact_voyage_point(console)?;
            self.await_dimension(FAR_DIMENSION)?;
        } else {
            plan.mark_capsule_built();
            plan.load_fuel(FAR_ROUND_TRIP_FUEL);
        }
        plan.mark_arrived_far();
        self.mine_far_ores(&mut plan)?;
        Ok(plan)
    }
}

#[cfg(test)]
mod tests;
