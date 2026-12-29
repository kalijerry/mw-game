//! 远外域起航、维度切换等待、信标定位与返航步骤。

use super::{
    plan_capsule_layout, plan_voyage_fuel, total_fuel_units, FuelBill, VoyagePlacement, FAR_FUELS,
    FAR_ROUND_TRIP_FUEL, VOYAGE_BEACON,
};
use crate::bot::{Bot, Stuck};
use mw_player::FrameInput;
use mw_world::{BlockPos, Coord};

/// 等待维度切换与落点地形就绪的最大帧数。
const DIM_WAIT_FRAMES: u32 = 3000;

/// 判断方块键是否匹配目标（忽略可选的 `base:` 前缀）。
pub fn block_matches_key(name: &str, key: &str) -> bool {
    let a = name.strip_prefix("base:").unwrap_or(name);
    let b = key.strip_prefix("base:").unwrap_or(key);
    a == b
}

impl Bot {
    /// 读取五档远行燃料的当前背包数量，顺序同 [`FAR_FUELS`]。
    pub(crate) fn voyage_fuel_stock(&self) -> [u32; 5] {
        FAR_FUELS.map(|key| self.have(key))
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

    /// 走到控制台或返航信标旁，空手发送使用命令（与服务端 `voyage::use_block` 对接）。
    pub(crate) fn interact_voyage_point(&mut self, at: BlockPos) -> Result<(), Stuck> {
        self.face(at)?;
        self.empty_hand()?;
        self.use_block(at)?;
        self.wait(0.5);
        Ok(())
    }

    /// 等待服务端完成维度切换并且落点周边地形就绪。
    pub(crate) fn await_dimension(&mut self, target_dim: &str) -> Result<(), Stuck> {
        for _ in 0..DIM_WAIT_FRAMES {
            if self.game.remote_ready() && self.game.active_dimension().as_str() == target_dim {
                self.await_ground();
                return Ok(());
            }
            self.tick(FrameInput::default());
        }
        Err(format!(
            "等待切换到维度 {target_dim} 超时（当前 {}）",
            self.game.active_dimension().as_str()
        ))
    }

    /// 等待服务端将玩家切回主世界并且落点周边地形就绪。
    pub(crate) fn await_main_dimension(&mut self) -> Result<(), Stuck> {
        for _ in 0..DIM_WAIT_FRAMES {
            if self.game.remote_ready() && self.game.active_dimension().is_main() {
                self.await_ground();
                return Ok(());
            }
            self.tick(FrameInput::default());
        }
        Err(format!(
            "等待返回主世界超时（当前 {}）",
            self.game.active_dimension().as_str()
        ))
    }

    /// 在当前已载入区块的半径 `radius` 格内查找指定方块（如服务端放置的返航信标）。
    pub(crate) fn find_nearby_block(&self, target: &str, radius: Coord) -> Option<BlockPos> {
        let origin = self.cell();
        let mut best: Option<(i128, BlockPos)> = None;
        for dx in -radius..=radius {
            for dz in -radius..=radius {
                for dy in -4 as Coord..=8 {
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

    /// 在外域使用返航信标返回主世界；未指定信标坐标时自动在脚边搜索 `voyage_beacon`。
    #[allow(dead_code)]
    pub(crate) fn return_from_far(&mut self, beacon: Option<BlockPos>) -> Result<(), Stuck> {
        if self.game.active_dimension().is_main() {
            return Ok(());
        }
        let target = beacon
            .or_else(|| self.placed(VOYAGE_BEACON))
            .or_else(|| self.find_nearby_block(VOYAGE_BEACON, 12))
            .ok_or_else(|| "在远外域未找到返航信标 voyage_beacon".to_owned())?;
        self.interact_voyage_point(target)?;
        self.await_main_dimension()
    }
}
