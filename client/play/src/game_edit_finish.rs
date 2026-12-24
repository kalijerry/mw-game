//! 动作钩子之后的收尾：把请求的结果落回界面与世界标记，被拒的挖掘按原因重试或提示，不再直接写世界。

use crate::game::VoxelGame;
use crate::survival::{Mode, Survival};
use mw_world::{BlockId, BlockPos};

impl VoxelGame {
    /// 直接写路径的收尾：生存里按采集门槛落一份掉落到地上，工具磨损一点。
    pub(crate) fn direct_finish(
        &mut self,
        at: BlockPos,
        block: Option<BlockId>,
        tool: Option<mw_items::ItemStack>,
        survival: Option<&mut Survival<'_>>,
        notices: &mut Vec<String>,
        drops: bool,
    ) {
        let (Some(s), Some(b)) = (survival, block) else {
            return;
        };
        if drops {
            if let Some(state) = self.dim.simulation.edit(mw_mod_drops::DROPS_ID) {
                state.base.loose.drop_broken(
                    self.registry.as_ref(),
                    s.items,
                    s.mode,
                    &self.bindings,
                    b,
                    at,
                );
            }
        }
        if s.mode != Mode::Survival {
            return;
        }
        let Some(held_stack) = tool.filter(|t| Some(*t) == s.inv.held()) else {
            return;
        };
        if s.items.get(held_stack.item).tool.is_none() {
            return;
        }
        match s.items.damage_tool(held_stack, 1) {
            Some(updated) => s.inv.inv.set(s.inv.selected, Some(updated)),
            None => {
                s.inv.inv.set(s.inv.selected, None);
                let name = crate::i18n::item_def_name(s.items.get(held_stack.item));
                notices.push(crate::i18n::tr_args("play.tool.broken", &[("name", &name)]));
            }
        }
    }
}
