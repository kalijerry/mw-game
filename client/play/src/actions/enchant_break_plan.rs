//! 单机阶段 3 挖掘请求规划：`silk_shape`/`auto_smelt` 替代标记、`area_work`（潜行降级 1×1）
//! 与 `vein_chain`（六邻域 BFS）额外目标请求拼装。

use crate::game::VoxelGame;
use crate::survival::{Mode, Survival};
use mw_player::Hit;
use mw_world::{BlockId, BlockPos};

impl VoxelGame {
    /// 联机挖掘时主格之外要一起挖的格子：按主手工具的范围或连锁铭刻算。
    pub(crate) fn remote_extra_breaks(
        &self,
        at: BlockPos,
        block: BlockId,
        target: Option<Hit>,
        sneak: bool,
        survival: Option<&Survival<'_>>,
    ) -> Vec<BlockPos> {
        let Some(s) = survival.filter(|s| s.mode == Mode::Survival) else {
            return Vec::new();
        };
        let face = target
            .and_then(|h| crate::game_edit::face_of(h.normal))
            .unwrap_or(0);
        self.enchant_extra_targets(at, block, face, sneak, s.inv.held(), s.items)
    }
}
