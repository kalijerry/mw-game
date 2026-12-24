//! 玩家挖放：先尽量变成动作请求，由 `base:actions` 钩子经 `mw-actions` 提交；
//! 基础接线表达不了的情形仍走原来的直接写路径（见 `actions` 模块说明）。

use crate::actions::{Action, ActionResult, Req, Tag, ACTIONS_ID};
use crate::game::VoxelGame;
use mw_player::CellVec;

/// 命中面法线对应的面编号：0 为 +x，1 为 -x，2 为 +y，3 为 -y，4 为 +z，5 为 -z。
pub(crate) fn face_of(n: CellVec) -> Option<u8> {
    match n.to_array() {
        [1, 0, 0] => Some(0),
        [-1, 0, 0] => Some(1),
        [0, 1, 0] => Some(2),
        [0, -1, 0] => Some(3),
        [0, 0, 1] => Some(4),
        [0, 0, -1] => Some(5),
        _ => None,
    }
}

impl VoxelGame {
    /// 把一条请求放进队列，下一步由 `base:actions` 钩子按到达序执行。结果见 [`Self::take_action_results`]。
    pub fn queue_action(&mut self, action: Action) {
        if let Some(state) = self.dim.simulation.edit(ACTIONS_ID) {
            state.actions.pending.push(Req {
                action,
                tag: Tag::External,
            });
        }
    }

    /// 取走已执行的外部请求的结果，按执行序。
    pub fn take_action_results(&mut self) -> Vec<ActionResult> {
        self.dim
            .simulation
            .edit(ACTIONS_ID)
            .map(|state| std::mem::take(&mut state.actions.results))
            .unwrap_or_default()
    }
}
