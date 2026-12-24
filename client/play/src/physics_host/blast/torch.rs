//! 用火把点炸药：单机当场点着引信，联机请服务端点。

use crate::VoxelGame;
use mw_mod_blast::{CHARGE_BLOCK, CHARGE_LIT_BLOCK};
use mw_player::{Hit as Target, UseAction};
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry};

impl VoxelGame {
    /// 手持火把对着炸药时给出那一格，不论引信是否已经在烧。
    fn torched_charge(&self, target: Option<Target>, held: Option<BlockId>) -> Option<BlockPos> {
        let name = |id| self.registry.def(id).map(|d| d.name.as_str());
        let torch = held.and_then(name)?.starts_with("base:torch");
        let [x, y, z] = target.filter(|_| torch)?.cell.to_array();
        let at = BlockPos::new(x, y, z);
        let block = name(self.dim.streamer.world().block(at)?)?;
        [CHARGE_BLOCK, CHARGE_LIT_BLOCK]
            .contains(&block)
            .then_some(at)
    }

    /// 联机时的同一个动作：请服务端点燃，本机不预测。
    pub(crate) fn pick_remote_light(
        &mut self,
        action: Option<UseAction>,
        target: Option<Target>,
        held: Option<BlockId>,
    ) -> bool {
        let place = matches!(action, Some(UseAction::Place(_)));
        let Some(at) = self.torched_charge(target, held).filter(|_| place) else {
            return false;
        };
        self.push_remote_use(crate::remote::RemoteCmd::Interact {
            pos: [at.x, at.y, at.z],
        });
        true
    }
}
