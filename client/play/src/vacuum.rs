//! 吸物箱的名单来自箱内样品。单机操作本地工厂，联机只发送使用请求。

use crate::survival::Survival;
use crate::VoxelGame;
use mw_factory_host::{is_vacuum_card, VACUUM_BLOCK};
use mw_world::{BlockPos, BlockRegistry};

impl VoxelGame {
    /// 当前位置是已加载的吸物箱时返回真，联机只查可见方块。
    pub fn is_vacuum_chest(&self, pos: BlockPos) -> bool {
        self.registry
            .lookup(VACUUM_BLOCK)
            .is_some_and(|id| self.block(pos) == Some(id))
    }

    pub(crate) fn vacuum_card_at<'a>(
        &self,
        pos: BlockPos,
        survival: Option<&'a Survival<'_>>,
    ) -> Option<&'a str> {
        let s = survival?;
        let key = &s.items.get(s.inv.held()?.item).key;
        (is_vacuum_card(key) && self.is_vacuum_chest(pos)).then_some(key)
    }
}
