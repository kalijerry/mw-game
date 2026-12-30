//! 远外域（`base:far`）远行舱搭建、装料、出发、采钨/铀规划与返程步骤。
//!
//! 部件布局与燃料规则与 `crates/mw-voyage` 及 `crates/mw-gates` 保持一致；
//! 所有偏移和世界坐标统一使用 64 位 [`Coord`] 与 [`BlockPos`]。

use crate::bot::{Bot, Stuck};
use crate::sense::Sense;
use mw_world::BlockPos;
use mw_worldgen::dimension::MAIN_ID;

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

/// 智能时代任务书「远域的钨」要求持有的矿石数。
const FAR_TUNGSTEN_STOCK: u32 = 64;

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
    /// 搭舱、起航，按任务书补采钨矿，再沿落点信标把矿带回主世界。
    pub fn run_far_voyage_step(
        &mut self,
        console: BlockPos,
        depth: u32,
    ) -> Result<VoyagePlan, Stuck> {
        let mut plan = VoyagePlan::new(console, 0, 0);
        self.await_voyage_inventory()?;
        let home_sense = if self.game.active_dimension().is_main() {
            let stock = self.have(FAR_ORE_TUNGSTEN);
            if stock >= FAR_TUNGSTEN_STOCK {
                self.diary
                    .note(format!("主世界背包已确认有钨矿 {stock} 件，直接接续"));
                plan.phase = VoyagePhase::Done;
                return Ok(plan);
            }
            plan.mark_parts_ready();
            self.build_voyage_capsule(console, depth)?;
            plan.mark_capsule_built();
            self.prepare_far_pick(depth)?;
            let bill = self.prepare_voyage_fuel(depth)?;
            plan.load_fuel(bill.units());
            self.interact_voyage_point(console, VOYAGE_CONSOLE)?;
            self.await_dimension(FAR_DIMENSION)?;
            plan.mark_arrived_far();
            let mut far_sense = Sense::new(&self.game);
            far_sense.all = self.sense.all;
            Some(std::mem::replace(&mut self.sense, far_sense))
        } else {
            self.require_far_dimension("从断点续跑")?;
            self.await_dimension(FAR_DIMENSION)?;
            plan.phase = VoyagePhase::MineFarOres;
            None
        };
        let result = self.collect_far_tungsten(&mut plan);
        if self.game.active_dimension().is_main() {
            let know_all = self.sense.all;
            self.sense = home_sense.unwrap_or_else(|| {
                let mut sense = Sense::new(&self.game);
                sense.all = know_all;
                sense
            });
        }
        result?;
        Ok(plan)
    }

    fn collect_far_tungsten(&mut self, plan: &mut VoyagePlan) -> Result<(), Stuck> {
        self.await_voyage_inventory()?;
        self.require_far_dimension("开始采钨")?;
        let beacon = self
            .find_nearby_block(VOYAGE_BEACON, 12)
            .ok_or_else(|| format!("远外域落点或断点 {:?} 附近找不到返航信标", self.cell()))?;
        self.diary.note(format!("远外域返航信标 {beacon:?}"));
        let before = self.have(FAR_ORE_TUNGSTEN);
        let seen = self.link.net.inventories;
        plan.need_tungsten = FAR_TUNGSTEN_STOCK.saturating_sub(before);
        let mined = self.mine_far_ores(plan, beacon);
        if let Err(error) = self.await_voyage_inventory() {
            return match mined {
                Ok(()) => Err(error),
                Err(mining) => Err(format!("远外域采钨中断：{mining}。背包：{error}")),
            };
        }
        let cargo = self.have(FAR_ORE_TUNGSTEN);
        let far_stock = self
            .require_far_dimension("核对远外域采钨背包")
            .and_then(|()| {
                if plan.need_tungsten > 0 && self.link.net.inventories == seen {
                    return Err("采钨后没有收到新的背包回执".into());
                }
                Ok(())
            });
        if cargo > 0 {
            self.keep(FAR_ORE_TUNGSTEN, cargo);
        }
        let returned = self.finish_far_return(beacon);
        if cargo > 0 {
            self.release(FAR_ORE_TUNGSTEN, cargo);
        }

        let after = match returned {
            Ok(after) => after,
            Err(error) => {
                return match mined {
                    Ok(()) => Err(error),
                    Err(mining) => Err(format!("远外域采钨中断：{mining}。返航：{error}")),
                };
            }
        };
        let net = after.saturating_sub(before);
        if let Err(error) = mined {
            return Err(format!(
                "远外域采钨中断，已同步主世界背包钨矿 {after} 件（净增 {net}，目标 {FAR_TUNGSTEN_STOCK}）：{error}"
            ));
        }
        far_stock.map_err(|error| {
            format!(
                "已回主世界，同步钨矿 {after} 件（净增 {net}），无法确认远外域采矿回执：{error}"
            )
        })?;
        let brought = far_mine::check_tungsten_cargo(before, cargo, after)?;
        self.diary.note(format!(
            "已回主世界：采前钨矿 {before}，远外域末次同步 {cargo}，返航后 {after}，本次带回净增 {brought}"
        ));
        plan.got_tungsten = brought;
        plan.prepare_backpack_return();
        plan.mark_returned_home();
        Ok(())
    }

    fn finish_far_return(&mut self, beacon: BlockPos) -> Result<u32, Stuck> {
        if self.game.active_dimension().as_str() == FAR_DIMENSION {
            if let Err(error) = self.return_from_far(beacon) {
                self.receive();
                if !self.game.active_dimension().is_main() {
                    return Err(error);
                }
            }
        }
        if !self.game.active_dimension().is_main() {
            return Err(format!(
                "远外域航行在维度 {} 中断，无法使用原信标 {beacon:?}",
                self.game.active_dimension().as_str()
            ));
        }
        self.await_dimension(MAIN_ID)?;
        self.await_voyage_inventory()?;
        if !self.game.active_dimension().is_main() {
            return Err("核对返程背包时已离开主世界".into());
        }
        Ok(self.have(FAR_ORE_TUNGSTEN))
    }
}

#[cfg(test)]
mod tests;
