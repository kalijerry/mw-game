//! 万象仪带在身上时的手感：放开飞行，空中失去后缓降。能不能算数以服务端为准。

use crate::{Survival, VoxelGame};

impl VoxelGame {
    /// 身上带着万象仪，可以飞。
    pub fn omni_flight(&self) -> bool {
        self.omni_carried
    }

    /// 每帧一次，在玩家移动之前按背包更新。
    pub(crate) fn omni_effects(&mut self, survival: Option<&Survival<'_>>) {
        let carried = survival.is_some_and(|s| {
            let item = s.items.id(mw_omni::ITEM);
            item.is_some_and(|id| s.inv.inv.count(id) > 0)
        });
        let body = &self.player.body;
        let airborne = !body.on_ground && !body.in_liquid;
        let soft = self.omni_cushion.step(carried, airborne);
        self.player.cfg.slow_fall = (soft && !carried).then_some(mw_omni::SLOW_FALL);
        self.omni_carried = carried;
    }
}
