//! 代玩执行催化熔炉与熔星炉熔炼路线（不发材料、不调创造电源）。

use super::*;
use crate::bot::{Bot, Stuck};
use crate::diary::Doing;
use crate::endgame::STAR_CORE_FUEL;
use crate::know::{How, Way};
use mw_world::BlockPos;

impl Bot {
    /// 按小型蓝图使用催化熔炉炼制 `catalyst_alloy_ingot` 或 `stellar_alloy_ingot`。
    /// 绝不调用 `/give` 或 `creative_source`；若液口尚无催化液，如实报错并指明所缺液量。
    pub(crate) fn run_catalyst_forge(
        &mut self,
        w: &Way,
        lots: u32,
        depth: u32,
    ) -> Result<(), Stuck> {
        let How::Machine(_, recipe_id) = &w.how else {
            return Err("催化熔炉做法无效".into());
        };
        let coil_tier = if recipe_id == CATALYST_STELLAR_ID {
            7
        } else {
            6
        };
        let fluid_key = if coil_tier == 7 {
            "catalyst_fluid_t7"
        } else {
            "catalyst_fluid_t6"
        };
        let product = self.book.product(w).ok_or("不知道催化熔炉产物")?;
        let ctrl = self.ensure_catalyst_forge(coil_tier, depth)?;
        let energy_pos = ctrl.offset([0, -1, 0]);
        let fluid_in = ctrl.offset([0, -1, 1]);
        let item_in = ctrl.offset([-1, 0, 0]);
        let item_out = ctrl.offset([1, 0, 0]);
        self.stoke(energy_pos, depth)?;
        let need_ml = CATALYST_FLUID_ML * lots;
        let have_ml: u32 = self.window(fluid_in).map_or(0, |win| {
            win.tanks
                .iter()
                .filter(|t| t.fluid == fluid_key)
                .map(|t| t.amount)
                .sum()
        });
        if have_ml < need_ml {
            return Err(format!(
                "催化熔炉液口只有 {have_ml} mL {fluid_key}，需要 {need_ml} mL（需经 catalyst_brewer 接管供液）"
            ));
        }
        for (item, count) in &w.inputs {
            if self.items.id(item).is_some() {
                self.feed(item_in, item, count * lots)?;
            }
        }
        let want = w.out * lots;
        let limit = CATALYST_SMELT_SECS as f32 * lots as f32 * 4.0 + 30.0;
        let was = std::mem::replace(&mut self.diary.doing, Doing::Wait);
        let mut spent = 0.0;
        let mut made = 0;
        let mut stoke_err = None;
        while made < want && spent < limit && !self.late() {
            self.wait(10.0);
            spent += 10.0;
            if !self.grid(energy_pos).1.is_empty() {
                if let Err(e) = self.stoke(energy_pos, depth) {
                    stoke_err = Some(e);
                    break;
                }
            }
            let out = self
                .window(item_out)
                .map_or_else(Vec::new, |win| win.outputs);
            made = out
                .iter()
                .filter(|(k, _)| *k == product)
                .map(|(_, n)| *n)
                .sum();
        }
        self.diary.doing = was;
        if let Some(e) = stoke_err {
            return Err(e);
        }
        self.collect(item_out)?;
        if made < want {
            return Err(format!(
                "催化熔炉等了 {spent:.0} 秒只出 {made}/{want} 件 {product}"
            ));
        }
        Ok(())
    }

    /// 若附近已有成形熔星炉则向燃料口与入料口投料并等待热锭口产出；否则诚实说明建造门槛。
    pub(crate) fn run_star_forge(&mut self, w: &Way, lots: u32, depth: u32) -> Result<(), Stuck> {
        let Some(ctrl) = self.placed(STAR_FORGE_CONTROLLER) else {
            return Err(format!(
                "熔星炉尚未建成：控制器需约 115 亿原始矿石（10×resolver_controller_t7），整机蓝图 {STAR_FORGE_BLUEPRINT_BLOCKS} 格，生存代玩无法空手搭建"
            ));
        };
        let ports = star_forge_smelt_ports(ctrl);
        let need_fuel = star_forge_fuel_needed(lots, false);
        // `make.rs::follow` 已备并留用 `lots` 份 `star_core_fuel`，仅补差额避免重复备料。
        let short = need_fuel.saturating_sub(self.have(STAR_CORE_FUEL));
        if short > 0 {
            let want_free = self.free(STAR_CORE_FUEL) + short;
            self.obtain(STAR_CORE_FUEL, want_free, depth + 1)?;
        }
        self.feed(ports.fuel_port, STAR_CORE_FUEL, need_fuel)?;
        self.feed(ports.item_in, CATALYST_ALLOY_INGOT, lots)?;
        let want = w.out * lots;
        let waves = lots.div_ceil(STAR_FORGE_SMELT_PARALLEL);
        let limit = STAR_FORGE_SMELT_SECS as f32 * waves as f32 * 6.0 + 30.0;
        let was = std::mem::replace(&mut self.diary.doing, Doing::Wait);
        let mut spent = 0.0;
        let mut made = 0;
        while made < want && spent < limit && !self.late() {
            self.wait(5.0);
            spent += 5.0;
            let out = self
                .window(ports.hot_out)
                .map_or_else(Vec::new, |win| win.outputs);
            made = out
                .iter()
                .filter(|(k, _)| k == STELLAR_ALLOY_INGOT)
                .map(|(_, n)| *n)
                .sum();
        }
        self.diary.doing = was;
        self.collect(ports.hot_out)?;
        if made < want {
            return Err(format!(
                "熔星炉等了 {spent:.0} 秒只出 {made}/{want} 件 {STELLAR_ALLOY_INGOT}"
            ));
        }
        Ok(())
    }

    fn ensure_catalyst_forge(&mut self, coil_tier: u8, depth: u32) -> Result<BlockPos, Stuck> {
        if let Some(ctrl) = self.placed(CATALYST_FORGE_CONTROLLER) {
            let coil_pos = ctrl.offset([0, 1, 0]);
            if coil_tier >= 7
                && crate::rigs::strip_ns(self.name(coil_pos)) == CATALYST_FORGE_COIL_T6
            {
                self.obtain(CATALYST_FORGE_COIL_T7, 1, depth + 1)?;
                self.reach(coil_pos)?;
                self.break_cell(coil_pos)?;
                self.place_with_sneak(CATALYST_FORGE_COIL_T7, coil_pos)?;
            }
            let energy_pos = ctrl.offset([0, -1, 0]);
            if self.grid(energy_pos).0.is_empty() {
                self.wire_up(CATALYST_FORGE_ENERGY_PORT_T6, energy_pos, depth)?;
            }
            return Ok(ctrl);
        }
        let ctrl = self.cell().offset([0, 1, 4]);
        let layout = catalyst_forge_layout(ctrl, coil_tier);
        let mut counts: BTreeMap<&'static str, u32> = BTreeMap::new();
        for &(k, _) in &layout {
            *counts.entry(k).or_default() += 1;
        }
        let parts: Vec<(String, u32)> = counts.into_iter().map(|(k, n)| (k.into(), n)).collect();
        self.supply(&parts, 1, depth)?;
        let res = self.build_catalyst_layout(ctrl, &layout, depth);
        for (k, n) in &parts {
            self.release(k, *n);
        }
        res?;
        Ok(ctrl)
    }

    fn build_catalyst_layout(
        &mut self,
        ctrl: BlockPos,
        layout: &[(&'static str, BlockPos)],
        depth: u32,
    ) -> Result<(), Stuck> {
        let energy_pos = ctrl.offset([0, -1, 0]);
        for (idx, &(key, pos)) in layout.iter().enumerate() {
            self.place_with_sneak(key, pos)?;
            // 底层三格落位后立刻给能量口接电，免得上层外壳挡住视线。
            if idx == 2 && self.grid(energy_pos).0.is_empty() {
                self.wire_up(CATALYST_FORGE_ENERGY_PORT_T6, energy_pos, depth)?;
            }
        }
        Ok(())
    }

    fn place_with_sneak(&mut self, item: &str, pos: BlockPos) -> Result<(), Stuck> {
        let was = std::mem::replace(&mut self.sneaking, true);
        let res = self.place_firmly(item, pos);
        self.sneaking = was;
        res
    }
}
