//! 整体搬迁器：哪些机器能整台搬走，以及把停放位置之间的内容挪过去。
//! 搬走和放下走的是载具搬机器的同一套（[`FactoryState::haul`]），内容先清空再停放，总数不变。

use crate::aboard::grounded;
use crate::FactoryState;
use mw_machine::Haul;
use mw_world::{BlockId, BlockPos};

impl FactoryState {
    /// `pos` 处名为 `name` 的 `block` 能不能用搬迁器整台拿走。占几格的设备由调用方先挡掉。
    /// `Ok(false)` 表示那里根本不是机器；`Err` 是给玩家看的拒绝原因。
    pub fn movable(&self, pos: BlockPos, block: BlockId, name: &str) -> Result<bool, &'static str> {
        let in_structure = self
            .structures
            .formed_cells()
            .iter()
            .any(|(_, cells)| cells.contains(&pos));
        if self.structures.is_controller(block) || in_structure {
            return Err("多方块结构的部件不能整个搬走。");
        }
        let shop = &self.industry.shop;
        let machines = &shop.factory.machines;
        if !machines.is_machine(block) {
            return Ok(false);
        }
        if grounded(name) || !shop.has_recipes(machines.base(block)) {
            return Err("这台设备离不开原地（要看周围环境或另有设置），不能整个搬走。");
        }
        if self.industry.covers.has(pos) {
            return Err("先把机器上贴着的面件拆下来。");
        }
        Ok(true)
    }

    /// `hold` 处是否停放着拿起来的机器。
    pub fn holds_moved(&self, hold: BlockPos) -> bool {
        self.industry.shop.factory.holds(hold)
    }

    /// 重做一步搬迁：`to` 是空格分开的三个坐标。
    pub(crate) fn apply_move(&mut self, from: BlockPos, to: &str) -> Result<(), String> {
        let mut parts = to.split(' ').map(|v| v.parse().ok());
        let mut next = || parts.next().flatten().ok_or("搬迁目的坐标无效");
        let to = BlockPos::new(next()?, next()?, next()?);
        self.haul(&[Haul { from, to, turn: 0 }]);
        Ok(())
    }
}
