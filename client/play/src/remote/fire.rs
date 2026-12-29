//! 联机拿矿石或泥土右键篝火、拿条痕板敲地面：不开窗、不睡觉，交服务端裁决。

use super::RemoteCmd;
use crate::game::VoxelGame;
use crate::survival::Survival;
use mw_player::UseAction;
use mw_sandbox::assay::STREAK_PLATE;
use mw_sandbox::campfire::{is_campfire, is_unlit_campfire, toss};
use mw_sandbox::campfire_cook::{cook_output, toggle_action};
use mw_world::{BlockPos, BlockRegistry};

impl VoxelGame {
    /// 返回这次右键是否已经作为撒火、直烤或浇灭/复燃发给服务端。
    pub(crate) fn pick_remote_fire(
        &mut self,
        action: Option<UseAction>,
        survival: Option<&Survival<'_>>,
    ) -> bool {
        let Some(UseAction::Use(c)) = action else {
            return false;
        };
        let block_name = self
            .block(BlockPos::new(c.x, c.y, c.z))
            .and_then(|id| self.registry.def(id))
            .map(|d| d.name.as_str());
        let is_lit = block_name.is_some_and(is_campfire);
        let is_unlit = block_name.is_some_and(is_unlit_campfire);
        let held_key = survival.and_then(|s| Some(s.items.get(s.inv.held()?.item).key.as_str()));
        let fire_op = held_key.is_some_and(|key| {
            (is_lit && (toss(key).is_some() || cook_output(key).is_some()))
                || ((is_lit || is_unlit) && toggle_action(is_lit, key).is_some())
        });
        let plate = held_key == Some(STREAK_PLATE);
        if !(plate || fire_op) {
            return false;
        }
        self.push_remote_use(RemoteCmd::ToolUse { pos: c.to_array() });
        true
    }
}
