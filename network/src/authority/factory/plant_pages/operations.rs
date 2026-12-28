//! 由权威模拟推进、交货和建造流程调用。读取页面不能消费库存、里程碑或交付记录。

use super::FactoryHost;
use mw_world::BlockPos;

impl FactoryHost {
    /// 从 `at` 旁边的磁阱给回本土的货舱取一份推进剂；不够返回 `false`。
    pub(in crate::authority) fn take_freight_propellant(&mut self, at: BlockPos) -> bool {
        self.state.take_freight_propellant(at)
    }

    /// 取走园区里程碑，交由任务系统结算。
    pub(in crate::authority) fn take_park_milestones(&mut self) -> Vec<&'static str> {
        self.state.take_park_milestones()
    }

    /// 合同验收后还没长出来的方块。
    pub(in crate::authority) fn contract_builds(
        &self,
    ) -> impl Iterator<Item = (BlockPos, &str)> + '_ {
        self.state.contract_builds()
    }

    /// 仅确认已经成功写入世界的合同方块。
    pub(in crate::authority) fn contract_built(&mut self, cells: &[BlockPos]) {
        self.state.contract_built(cells);
    }

    /// 取走合同里程碑，交由任务系统结算。
    pub(in crate::authority) fn take_contract_milestones(&mut self) -> Vec<String> {
        self.state.take_contract_milestones()
    }

    /// 铁路上次以来交货换成的任务计数。
    pub(in crate::authority) fn take_rail_signals(&mut self) -> Vec<(String, u32)> {
        let mut out = self.state.take_rail_signals();
        out.extend(self.state.take_haul_signals());
        out
    }
}
