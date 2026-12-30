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
        self.update_chain_preview(target, input, survival);
        let MiningEvent::Break(cell) = *mining else {
            return None;
        };
        let p = BlockPos::new(cell.x, cell.y, cell.z);
        if !self.adventure_allows_break(p, survival) {
            *mining = MiningEvent::Idle;
            return None;
        }
        let pre_break = self.block(p).map(|b| (p, b));
        // 连锁：只预测点中的格子，带出哪些等服务端的区块更新。
        if self.chaining(survival) {
            let face = target
                .and_then(|h| crate::game_edit::face_of(h.normal))
                .unwrap_or(2);
            let click = super::edits::RemoteClick {
                pos: [p.x, p.y, p.z],
                face,
                hand: 0,
                look: mw_world::LOOK_NONE,
            };
            if !self.predict_remote_place(p, AIR, Some(click)) {
                *mining = MiningEvent::Idle;
                return None;
            }
            self.fx.note_local_break([cell.x, cell.y, cell.z]);
            self.warn_remote_wear(survival, notes);
            return pre_break;
        }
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
