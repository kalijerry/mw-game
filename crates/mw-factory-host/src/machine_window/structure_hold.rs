//! 工艺结构借调度停机管自己的控制器（散架、升温、装配线按段推进），窗口不能把它当成开关件停机。

use super::{ProcessWindow, WindowState, PICK_RECIPE_IDLE};
use crate::FactoryState;
use mw_machine::{Machine, MachineView};
use mw_world::BlockPos;

impl FactoryState {
    /// 结构自己停住控制器时改报真实状态；玩家用开关件或遥控停的机器原样返回。
    pub(super) fn structure_hold(
        &self,
        pos: BlockPos,
        process: Option<&ProcessWindow>,
        unpicked: bool,
        (state, reason): (WindowState, u8),
    ) -> (WindowState, u8) {
        let Some(p) = process else {
            return (state, reason);
        };
        // 停着、原因是“开关件”、玩家和遥控又都没停它，才是结构自己停的。
        let enabled = self.industry.read_machine(pos, Machine::assembly_enabled);
        if state != WindowState::Idle || reason != self.switched(pos) || enabled != Some(true) {
            return (state, reason);
        }
        let busy = self.industry.read_machine(pos, |m| !m.batches().is_empty());
        if p.formed && p.stall == 0 && busy == Some(true) {
            (WindowState::Running, 0)
        } else {
            (
                WindowState::Idle,
                if unpicked { PICK_RECIPE_IDLE } else { 0 },
            )
        }
    }
}
