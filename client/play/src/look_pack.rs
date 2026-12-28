//! 玩法包的只读准星信息与生物倒地状态。联机局的玩法包状态不在本机推进，这里只读取。

use crate::look_extra::LookLine;
use crate::VoxelGame;
use mw_world::BlockPos;

impl VoxelGame {
    pub(crate) fn look_pack_block(&self, pos: BlockPos, block_id: &str) -> Vec<LookLine> {
        let mut lines = crate::look_culture::lines(block_id);
        let state = self.dim.simulation.state();
        if state.packs.is_empty() {
            return lines;
        }
        let world = self.dim.streamer.world();
        let registry = &*self.registry;
        let items = &state.base.items;
        for pack in &state.packs {
            lines.extend(pack.look_block(pos, block_id, world, registry, items));
        }
        lines
    }

    pub(crate) fn actor_is_down(&self, actor_id: u64) -> bool {
        if self.remote_down(actor_id) {
            return true;
        }
        let now = self.dim.simulation.now_ms();
        let packs = &self.dim.simulation.state().packs;
        packs.iter().any(|pack| pack.actor_down(actor_id, now))
    }

    pub(crate) fn look_pack_actor(&self, actor_id: u64, kind_name: &str) -> Vec<LookLine> {
        let state = self.dim.simulation.state();
        if state.packs.is_empty() {
            return Vec::new();
        }
        let world = self.dim.streamer.world();
        let items = &state.base.items;
        let mut lines = Vec::new();
        for pack in &state.packs {
            lines.extend(pack.look_actor(actor_id, kind_name, world, items));
        }
        lines
    }
}
