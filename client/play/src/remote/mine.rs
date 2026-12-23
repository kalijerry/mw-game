//! 联机挖掘：主格和范围、连锁带出的格子先在本机预测，再逐格发给服务端。

use crate::game::VoxelGame;
use crate::survival::Survival;
use mw_player::{FrameInput, Hit, MiningEvent};
use mw_world::{BlockId, BlockPos, AIR};

impl VoxelGame {
    /// 处理本帧挖掘结果，返回挖掉的主格原来的方块。预测不了时把事件改回空闲。
    pub(crate) fn remote_mine(
        &mut self,
        mining: &mut MiningEvent,
        target: Option<Hit>,
        input: &FrameInput,
        survival: Option<&Survival<'_>>,
        notes: &mut Vec<String>,
    ) -> Option<(BlockPos, BlockId)> {
        let MiningEvent::Break(cell) = *mining else {
            return None;
        };
        let p = BlockPos::new(cell.x, cell.y, cell.z);
        let pre_break = self.block(p).map(|b| (p, b));
        // 额外格子要在主格预测成空气之前算。
        let extras = pre_break.map_or_else(Vec::new, |(_, b)| {
            self.remote_extra_breaks(p, b, target, input.movement.sneak, survival)
        });
        if !self.predict_remote_edit(p, AIR) {
            *mining = MiningEvent::Idle;
            return None;
        }
        self.fx.note_local_break([cell.x, cell.y, cell.z]);
        self.warn_remote_wear(survival, notes);
        // 逐格发给服务端，权限和触达由它核对。
        for extra in extras {
            self.predict_remote_edit(extra, AIR);
        }
        pre_break
    }
}
