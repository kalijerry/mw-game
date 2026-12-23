//! 挖载具或大环上的箱子、熔炉：背包装不下里面的东西时服务端会拒绝，等它认了再出破坏声。
//!
//! 联机时本机不知道里面装着什么，画面照旧先挖开，被拒绝时换回来。
use crate::game::VoxelGame;
use mw_space_store::SpaceKey;
use mw_world::{BlockId, BlockPos, AIR};

/// 挖了、还没出声的一格。
pub(super) struct Hushed {
    key: SpaceKey,
    at: BlockPos,
    block: BlockId,
}

impl VoxelGame {
    /// 刚在本机挖掉了 `at` 处的 `block`：装东西的先记下，其余的马上出声。
    pub(super) fn sound_dug(&mut self, key: SpaceKey, at: BlockPos, block: BlockId) {
        if self.holds(block) {
            if let Some(yard) = self.dim.spaces.yard.as_mut() {
                yard.online.hushed.push(Hushed { key, at, block });
            }
        } else if let Some(center) = self.dim.spaces.world_center(key, at) {
            self.dim.spaces.note_break(block, center);
        }
    }

    /// 每帧一次：服务端认了的出声，被拒绝的不出声。
    pub(crate) fn sound_settled(&mut self) {
        let host = &mut self.dim.spaces;
        let Some(yard) = host.yard.as_mut() else {
            return;
        };
        let playback = &yard.online.playback;
        let all = std::mem::take(&mut yard.online.hushed);
        let (wait, done): (Vec<_>, Vec<_>) = all
            .into_iter()
            .partition(|h| playback.guessing(h.key, h.at));
        yard.online.hushed = wait;
        for h in done {
            let dug = host.spaces.get(h.key).is_some_and(|s| s.get(h.at) == AIR);
            if let Some(center) = host.world_center(h.key, h.at).filter(|_| dug) {
                host.note_break(h.block, center);
            }
        }
    }
}
