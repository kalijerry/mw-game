//! 联机或本机服务右键唱片机：把方块位置交给服务端 `jukebox` 意图裁决插入、弹出或开启箱体联动轮播。

use super::RemoteCmd;
use crate::game::VoxelGame;
use crate::survival::Survival;
use mw_mod_containers::jukebox::JUKEBOX_BLOCK;
use mw_player::{FrameInput, FrameOutput as PlayerOutput, UseAction};
use mw_world::{BlockPos, BlockRegistry};

impl VoxelGame {
    /// 右键交互桌面道具方块（万象仪与唱片机）。
    pub(crate) fn pick_remote_props(
        &mut self,
        input: &FrameInput,
        out: &PlayerOutput,
        survival: Option<&Survival<'_>>,
    ) -> bool {
        self.pick_remote_omni(input, out, survival) || self.pick_remote_jukebox(input, out)
    }

    /// 返回这次右键是否被唱片机接走。
    pub(crate) fn pick_remote_jukebox(&mut self, input: &FrameInput, out: &PlayerOutput) -> bool {
        let Some(hit) = out.target else {
            return false;
        };
        let at = BlockPos::new(hit.cell.x, hit.cell.y, hit.cell.z);
        let id = self.block(at);
        let def = id.and_then(|id| self.registry.def(id));
        if def.is_none_or(|d| d.name != JUKEBOX_BLOCK) {
            return false;
        }
        let using = matches!(out.action, Some(UseAction::Use(_)));
        if input.use_pressed {
            self.push_remote_use(RemoteCmd::Intent {
                system: "jukebox".into(),
                verb: "use".into(),
                arg: format!("{} {} {}", at.x, at.y, at.z),
            });
        }
        input.use_pressed || using
    }
}
