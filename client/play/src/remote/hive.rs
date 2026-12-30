//! 联机右键野生蜂巢：蜂巢不是可使用方块，本机认出它后发使用命令，收蜂由服务端裁决。

use crate::game::VoxelGame;
use crate::survival::Survival;
use mw_player::FrameInput;

impl VoxelGame {
    /// 返回这次右键是否已经用在野生蜂巢或蜂巢定位器上，是的话顺手拿掉本帧的放置。手持取巢勺时交给农活那条线。
    pub(crate) fn pick_remote_hive(
        &mut self,
        input: &FrameInput,
        out: &mut mw_player::FrameOutput,
        survival: Option<&Survival<'_>>,
        notices: &mut Vec<String>,
    ) -> bool {
        #[cfg(feature = "vault")]
        if self.use_hive_locator(input.use_pressed, out.action, survival, notices) {
            return true;
        }
        #[cfg(feature = "husbandry")]
        {
            use mw_world::{BlockPos, BlockRegistry};
            let (true, Some(hit), Some(s)) = (input.use_pressed, out.target, survival) else {
                return false;
            };
            let held = s.inv.held().map(|h| s.items.get(h.item).key.as_str());
            let at = BlockPos::new(hit.cell.x, hit.cell.y, hit.cell.z);
            let wild = self
                .block(at)
                .and_then(|b| self.registry.def(b))
                .is_some_and(|d| mw_pack_view::is_wild_hive(&d.name));
            if !wild || held == Some("tool_hive_scoop") {
                return false;
            }
            // 蜂王和雄蜂各占一格，腾不出就照单机提示，不发命令。
            if s.inv.inv.slots().iter().filter(|x| x.is_none()).count() < 2 {
                notices.push(crate::i18n::tr("play.husbandry.hive_no_room"));
            } else {
                let pos = [at.x, at.y, at.z];
                self.push_remote_use(super::RemoteCmd::ToolUse { pos });
            }
            out.action = None;
            true
        }
        #[cfg(not(feature = "husbandry"))]
        {
            let _ = (input, out, survival, notices);
            false
        }
    }
}
