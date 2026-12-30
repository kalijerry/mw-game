//! 化工反应炉：三节多方块的端口常量、摆放顺序、催化剂与配方匹配辅助。
//!
//! 通用接管版面由 [`super::route`] 计算：任意位置的反应炉、单/双支线和混合机器都能摆下。

use super::layout::{Layout, Piece, FREE_SOURCE};
use super::route::{has_reactor, layout_plan, CoverOp};
use super::{Plan, Stage};
use crate::bot::{Bot, Stuck};
use mw_play::RecipeRow;
use mw_world::BlockPos;

/// 耗材口、出料口与流体进出端口相对控制器的位置。
pub(super) const SUPPLY: [i32; 3] = [-1, 0, 1];
pub(super) const ITEM_OUT: [i32; 3] = [4, 0, 0];
pub(super) const FLUID_IN: [[i32; 3]; 2] = [[1, 0, -1], [2, 0, -1]];
pub(super) const FLUID_OUT: [[i32; 3]; 2] = [[1, 0, 1], [2, 0, 1]];
/// 催化剂物品键；一个够五十批。
pub(super) const CATALYST: &str = "catalyst";
const BATCHES_PER_CATALYST: u32 = 50;
/// 线圈从冷到热另外多等的秒数。
pub(super) const WARM_UP: f64 = 120.0;

pub(super) fn is_reactor(machine: &str) -> bool {
    machine.starts_with("chem_controller_t")
}

/// 跑 `batches` 批至少要往耗材口放几个催化剂。
pub(super) fn catalyst_need(batches: u32) -> u32 {
    batches.div_ceil(BATCHES_PER_CATALYST).max(1)
}

/// 除控制器以外的结构件，按摆放顺序：先脚下，再中层外壳、控制器与各口，最后头顶线圈。
pub(super) fn parts(controller: &str) -> Vec<Piece> {
    let tier = controller.rsplit('_').next().unwrap_or("t2");
    let mut out: Vec<Piece> = Vec::new();
    let mut put = |item: String, at: [i32; 3]| out.push((item, at));
    put("catalyst_bed".into(), [0, -1, 0]);
    for x in 1..=3 {
        put(format!("shell_{tier}"), [x, -1, 0]);
    }
    // 控制器脚下的催化床不是整方块，点不上：先摆中层外壳，贴着它的侧面摆控制器。
    for x in 1..=3 {
        put(format!("shell_{tier}"), [x, 0, 0]);
    }
    put(controller.into(), [0, 0, 0]);
    put("port_item_out".into(), ITEM_OUT);
    put("port_item_in".into(), [0, 0, -1]);
    put("port_supply".into(), SUPPLY);
    for [x, y, z] in FLUID_IN {
        put(format!("port_fluid_in_{tier}"), [x, y, z]);
    }
    for [x, y, z] in FLUID_OUT {
        put(format!("port_fluid_out_{tier}"), [x, y, z]);
    }
    put(format!("port_energy_{tier}"), [0, 0, 1]);
    put("reaction_coil_t2".into(), [0, 1, 0]);
    out
}

/// 按产物、固体料数量与流体输入键精确匹配窗口里的配方行（覆盖无固体料与同料异产物）。
pub(super) fn match_stage_recipe(recipes: &[RecipeRow], stage: &Stage) -> Option<u32> {
    let fluid_count = stage.inputs.len().saturating_sub(stage.items.len());
    recipes
        .iter()
        .find(|r| {
            let gives = r
                .outputs
                .iter()
                .chain(&r.fluid_outputs)
                .any(|(k, _)| k == &stage.product);
            let solid_ok = r.inputs.len() == stage.items.len()
                && stage
                    .items
                    .iter()
                    .all(|(k, n)| r.inputs.iter().any(|(ik, in_n)| ik == k && in_n == n));
            let fluid_ok = r.fluid_inputs.len() == fluid_count
                && r.fluid_inputs
                    .iter()
                    .all(|(k, _)| stage.inputs.contains(k));
            let first_ok = stage.ml_in == 0
                || r.fluid_inputs
                    .first()
                    .is_some_and(|(_, ml)| *ml == stage.ml_in);
            gives && solid_ok && fluid_ok && first_ok
        })
        .map(|r| r.id)
}

/// 估计整条反应炉线各级依次加工的总时长（秒），用于放宽串联等候时限。
pub(super) fn stage_wait_secs(line: &[&Stage], counts: &[u32]) -> f64 {
    let book = mw_play::station_book().ok();
    line.iter()
        .zip(counts)
        .map(|(s, &n)| {
            let ms = book
                .as_ref()
                .and_then(|b| {
                    b.fluids().iter().find(|r| {
                        let gives = r
                            .items_out
                            .iter()
                            .chain(&r.fluids_out)
                            .any(|(k, _)| k == &s.product);
                        gives
                            && r.items_in == s.items
                            && r.fluids_in.first().map_or(0, |(_, ml)| *ml) == s.ml_in
                    })
                })
                .map_or(20_000, |r| r.time_ms);
            f64::from(ms) / 1000.0 * f64::from(n)
        })
        .sum()
}

impl Layout {
    /// 是不是反应炉版面。
    pub(super) fn is_furnace(&self) -> bool {
        self.pieces.iter().any(|p| p.0 == "catalyst_bed")
    }
}

impl Bot {
    /// 只要整条线包含至少一台反应炉且有创造电源，就走通用反应炉接管版面。
    pub(super) fn reactor_fits(&self, line: &Plan) -> bool {
        self.free(FREE_SOURCE) > 0 && has_reactor(line)
    }

    pub(super) fn reactor_layout(&self, line: &Plan) -> Layout {
        let footprint = |m: &str| self.footprint(m);
        let cable = |m: &str| crate::power::cable_for_tier(crate::power::station_tier(m));
        let routed = layout_plan(line, &footprint, &cable);
        Layout {
            pieces: routed.pieces,
            homes: routed.homes,
            boiler: None,
            bulk: routed.bulk,
            links: Vec::new(),
            covers: routed.covers,
            taps: Vec::new(),
            arrows: routed.arrows,
            vents: routed.vents,
            sources: routed.sources,
            boosted: false,
        }
    }

    /// 放某节管之前，依次执行挂在该格上的非反应炉贴泵操作。
    pub(super) fn apply_covers(
        &mut self,
        origin: BlockPos,
        covers: &[CoverOp],
        cell: [i32; 3],
    ) -> Result<(), Stuck> {
        for op in covers.iter().filter(|c| c.cell == cell) {
            let was = self.sneaking;
            self.sneaking = true;
            let res = self.pump_cover(origin.offset(op.machine), op.face, op.pull, op.outlet);
            self.sneaking = was;
            res?;
        }
        Ok(())
    }

    /// 走到耗材口附近再塞催化剂，避免站在控制器北侧隔得太远触发 `OutOfReach`。
    pub(super) fn load_catalyst(&mut self, home: BlockPos, batches: u32) -> Result<(), Stuck> {
        let supply = home.offset(SUPPLY);
        self.face(supply)?;
        self.insert(supply, CATALYST, catalyst_need(batches))
    }

    /// 取回耗材口剩余催化剂和出料口残留成品。
    pub(super) fn cleanup_reactor(&mut self, home: BlockPos) {
        let supply = home.offset(SUPPLY);
        if self.face(supply).is_ok() {
            let _ = self.unload(supply);
        }
        let _ = self.collect(home.offset(ITEM_OUT));
    }
}
