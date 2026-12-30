//! 远外域起航、维度切换等待、信标定位与返航步骤。

use super::{
    plan_capsule_layout, plan_voyage_fuel, total_fuel_units, FuelBill, VoyagePlacement,
    FAR_DIMENSION, FAR_FUELS, FAR_ROUND_TRIP_FUEL, VOYAGE_BEACON,
};
use crate::bot::{Bot, Stuck};
use mw_player::FrameInput;
use mw_world::{BlockPos, Coord};
use mw_worldgen::dimension::MAIN_ID;

/// 等待维度切换与落点地形就绪的最大帧数。
const DIM_WAIT_FRAMES: u32 = 3000;

/// 判断方块键是否匹配目标（忽略可选的 `base:` 前缀）。
pub fn block_matches_key(name: &str, key: &str) -> bool {
    let a = name.strip_prefix("base:").unwrap_or(name);
    let b = key.strip_prefix("base:").unwrap_or(key);
    a == b
}

impl Bot {
    /// 按 [`FAR_FUELS`] 顺序读取服务端扣燃料所用的主背包。
    pub(crate) fn voyage_fuel_stock(&self) -> [u32; 5] {
        FAR_FUELS.map(|key| self.items.id(key).map_or(0, |id| self.inv.inv.count(id)))
    }

    /// 按布局补齐并摆放任意远行结构（远行舱、钻机、货运发射台共用）。
    pub(crate) fn place_voyage_layout(
        &mut self,
        layout: &[VoyagePlacement],
        depth: u32,
    ) -> Result<(), Stuck> {
        for part in layout {
            if self.rig_module_present(part.item, part.pos) {
                continue;
            }
            self.obtain(part.item, 1, depth + 1)?;
            self.keep(part.item, 1);
            let res = self.place_rig_module(part.item, part.pos);
            self.release(part.item, 1);
            res?;
        }
        Ok(())
    }

    /// 在 `console` 处按布局补齐并摆放二级远行舱全部部件。
    pub(crate) fn build_voyage_capsule(
        &mut self,
        console: BlockPos,
        depth: u32,
    ) -> Result<Vec<VoyagePlacement>, Stuck> {
        let layout = plan_capsule_layout(console);
        self.place_voyage_layout(&layout, depth)?;
        Ok(layout)
    }

    /// 备齐远外域往返所需燃料（五档按大罐→燃料棒→焦炭→煤顺序核对，不足时补采煤）。
    pub(crate) fn prepare_voyage_fuel(&mut self, depth: u32) -> Result<FuelBill, Stuck> {
        let stock = self.voyage_fuel_stock();
        if let Some(bill) = plan_voyage_fuel(FAR_ROUND_TRIP_FUEL, stock) {
            return Ok(bill);
        }
        let have_units = total_fuel_units(stock);
        let need_coal = FAR_ROUND_TRIP_FUEL.saturating_sub(have_units);
        if need_coal > 0 {
            let want = self.have("coal").saturating_add(need_coal as u32);
            self.obtain("coal", want, depth + 1)?;
        }
        plan_voyage_fuel(FAR_ROUND_TRIP_FUEL, self.voyage_fuel_stock())
            .ok_or_else(|| "远外域往返燃料不足".to_owned())
    }

    /// 走到控制台或返航信标旁，空手右键使用。
    pub(super) fn interact_voyage_point(&mut self, at: BlockPos, key: &str) -> Result<(), Stuck> {
        let dimension = self.game.active_dimension().as_str().to_owned();
        self.face(at)
            .map_err(|why| format!("走不到 {key} {at:?}：{why}"))?;
        self.receive();
        if self.game.active_dimension().as_str() != dimension.as_str() {
            return Err(format!("走向 {key} {at:?} 时已离开维度 {dimension}"));
        }
        if !block_matches_key(self.name(at), key) {
            return Err(format!("在 {at:?} 找不到 {key}"));
        }
        self.empty_hand()?;
        let point = self
            .sight_on(at)
            .ok_or_else(|| format!("看不见 {key} {at:?}"))?;
        self.aim(point);
        self.receive();
        if self.game.active_dimension().as_str() != dimension.as_str()
            || !block_matches_key(self.name(at), key)
        {
            return Err(format!("使用前无法在维度 {dimension} 确认 {key} {at:?}"));
        }
        let (mouse_delta, _) = self.turn_to(point);
        let (hit, _) = self.tick_observed(FrameInput {
            mouse_delta,
            use_pressed: true,
            ..FrameInput::default()
        });
        if !hit.is_some_and(|hit| hit.cell.to_array() == [at.x, at.y, at.z]) {
            return Err(format!("右键没点中 {key} {at:?}"));
        }
        Ok(())
    }

    pub(super) fn require_far_dimension(&self, action: &str) -> Result<(), Stuck> {
        let current = self.game.active_dimension().as_str();
        if current != FAR_DIMENSION {
            return Err(format!(
                "{action}需要在远外域 {FAR_DIMENSION}（当前 {current}）"
            ));
        }
        Ok(())
    }

    /// 等在途的玩家动作收尾，并确认至少装过一份权威背包。
    pub(super) fn await_voyage_inventory(&mut self) -> Result<(), Stuck> {
        for _ in 0..DIM_WAIT_FRAMES {
            self.receive();
            if let Some(error) = &self.link.net.lost {
                return Err(format!("远外域航行同步中断：{error}"));
            }
            if self.game.remote_ready()
                && self.link.net.pending.is_empty()
                && self.link.net.inventories > 0
            {
                return Ok(());
            }
            self.raw_frame(&FrameInput::default(), crate::bot::DT);
        }
        Err("等待远外域航行的落点及背包同步超时".into())
    }

    /// 等待服务端完成维度切换并且落点周边地形就绪。
    pub(crate) fn await_dimension(&mut self, target_dim: &str) -> Result<(), Stuck> {
        for _ in 0..DIM_WAIT_FRAMES {
            self.receive();
            let current = self.game.active_dimension().as_str();
            if current != MAIN_ID && current != FAR_DIMENSION {
                return Err(format!(
                    "等待切换到维度 {target_dim} 时进入了意外维度 {current}"
                ));
            }
            if let Some(error) = &self.link.net.lost {
                return Err(format!("等待切换到维度 {target_dim} 时同步中断：{error}"));
            }
            if self.game.remote_ready() && current == target_dim {
                self.await_ground();
                if self.game.remote_ready() && self.game.active_dimension().as_str() == target_dim {
                    return Ok(());
                }
            }
            self.tick(FrameInput::default());
        }
        Err(format!(
            "等待切换到维度 {target_dim} 超时（当前 {}）",
            self.game.active_dimension().as_str()
        ))
    }

    /// 在当前已载入区块的半径 `radius` 格内查找指定方块（如服务端放置的返航信标）。
    pub(crate) fn find_nearby_block(&self, target: &str, radius: Coord) -> Option<BlockPos> {
        let origin = self.cell();
        let mut best: Option<(i128, BlockPos)> = None;
        for dx in -radius..=radius {
            for dz in -radius..=radius {
                for dy in -radius..=radius {
                    let pos = BlockPos::new(origin.x + dx, origin.y + dy, origin.z + dz);
                    if !block_matches_key(self.name(pos), target) {
                        continue;
                    }
                    let d2 = i128::from(dx) * i128::from(dx)
                        + i128::from(dy) * i128::from(dy)
                        + i128::from(dz) * i128::from(dz);
                    if best.is_none_or(|(b, _)| d2 < b) {
                        best = Some((d2, pos));
                    }
                }
            }
        }
        best.map(|(_, pos)| pos)
    }

    /// 沿落点记下的信标坐标返航，等主世界入场后再交还控制。
    pub(super) fn return_from_far(&mut self, beacon: BlockPos) -> Result<(), Stuck> {
        self.require_far_dimension("使用返航信标")?;
        self.interact_voyage_point(beacon, VOYAGE_BEACON)?;
        self.await_dimension(MAIN_ID)
    }
}
