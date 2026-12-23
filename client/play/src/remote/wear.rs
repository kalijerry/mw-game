//! 联机工具损坏提示：耐久由服务端扣，本机在用掉最后一点时照单机给出提示。

use crate::survival::{Mode, Survival};
use crate::VoxelGame;

impl VoxelGame {
    /// 手里的工具只剩最后一点耐久、这一下用掉就会坏时记一条提示。在发出磨损工具的操作时调用。
    pub(crate) fn warn_remote_wear(
        &self,
        survival: Option<&Survival<'_>>,
        notices: &mut Vec<String>,
    ) {
        let Some(s) = survival.filter(|s| s.mode == Mode::Survival) else {
            return;
        };
        let Some(held) = s.inv.held() else {
            return;
        };
        let def = s.items.get(held.item);
        if def.tool.is_some() && s.items.damage_tool(held, 1).is_none() {
            let name = crate::i18n::item_def_name(def);
            notices.push(crate::i18n::tr_args("play.tool.broken", &[("name", &name)]));
        }
    }
}
