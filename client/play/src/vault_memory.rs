//! 联机记忆卡：手持右键把设置贴上去，潜行右键把这一格的设置抄下来。

use crate::remote::WindowAsk;
use crate::{Survival, VoxelGame};
use mw_items::ItemStack;
use mw_vault_host::MEMORY_ITEM;
use mw_world::{BlockAccess, BlockPos, BlockRegistry};

impl VoxelGame {
    /// 手上是记忆卡、点的是能抄贴设置的方块时，返回这次是不是抄（潜行）。
    pub fn online_memory_use(&self, pos: BlockPos, held: Option<ItemStack>) -> Option<bool> {
        let held = held.is_some_and(|h| self.items().get(h.item).key == MEMORY_ITEM);
        let block = self.dim.streamer.world().block(pos)?;
        let target = [
            "base:vault_port_out",
            "base:vault_port_signal",
            "base:vault_bulk_core",
        ]
        .iter()
        .any(|name| self.registry().lookup(name) == Some(block));
        (held && target).then_some(self.player.body.crouching)
    }

    /// 潜行右键不算“使用方块”，拿着记忆卡时另行认出来。
    pub(crate) fn ask_memory_copy(
        &self,
        input: &mw_player::FrameInput,
        target: Option<mw_player::Hit>,
        survival: Option<&Survival<'_>>,
        ask: &mut WindowAsk,
    ) {
        let Some(hit) = target.filter(|_| input.use_pressed) else {
            return;
        };
        let at = BlockPos::new(hit.cell.x, hit.cell.y, hit.cell.z);
        let held = survival.and_then(|s| s.inv.held());
        if self.online_memory_use(at, held) == Some(true) {
            ask.vault = Some(at);
        }
    }
}
