//! 单机取芯：手持取芯钻右键矿根拿样本，规则与服务端同在 `mw-factory-host`。

use crate::game::VoxelGame;
use crate::survival::Survival;
use mw_world::{BlockPos, BlockRegistry};

impl VoxelGame {
    /// 手里的东西在 `pos` 上能取到的样本键；不是取芯场合返回 `None`。
    pub(crate) fn core_sample_at(
        &self,
        pos: BlockPos,
        survival: Option<&Survival<'_>>,
    ) -> Option<String> {
        let s = survival?;
        let held = &s.items.get(s.inv.held()?.item).key;
        let def = self.registry.def(self.block(pos)?)?;
        mw_factory_host::core_sample(held, &def.name)
    }
}
