//! 联机铭刻：收下服务端的历练与候选数值，把操作发过去。

use super::inv::RemoteCmd;
use crate::game::VoxelGame;
use crate::survival::Survival;
use mw_items::enchant::ToolEnchantMod;
use mw_items::enchant_stats::{durability_permille, tool_enchant_state, CombinedArmorEnchant};

/// 服务端发来的历练与铭刻候选数值。
#[derive(Clone, Copy, Debug, Default)]
pub struct RemoteEnchant {
    /// 历练与候选池推进序号。
    pub progress: mw_items::PlayerProgress,
    /// 本人的玩家编号。
    pub player: u64,
    /// 候选池种子。
    pub seed: u64,
}

/// 联机时手持工具与护甲的铭刻效果；过热和耐久由服务端结算。
pub(crate) fn remote_gear(
    s: &Survival<'_>,
    suspended: &mut [bool; 4],
) -> (ToolEnchantMod, CombinedArmorEnchant, bool, [bool; 4]) {
    let held = s.inv.held();
    let tool = held.map_or_else(ToolEnchantMod::default, |h| {
        let (tool, unstable, ..) = tool_enchant_state(s.items, h, false);
        let spent = unstable && durability_permille(s.items, h) < 200;
        if spent {
            ToolEnchantMod::default()
        } else {
            tool
        }
    });
    let armor = s.inv.armor_enchant_summary(s.items, *suspended);
    for (slot, held) in suspended.iter_mut().enumerate() {
        *held = armor.has_unstable[slot] && !armor.active[slot];
    }
    (tool, armor, false, *suspended)
}

impl VoxelGame {
    /// 联机时服务端发来的铭刻数值；单机返回空。
    pub(crate) fn remote_enchant(&self) -> Option<RemoteEnchant> {
        self.remote_edits.as_ref().map(|edits| edits.sync.ench)
    }

    /// 收下服务端发来的历练与铭刻候选数值。
    pub fn adopt_enchant_progress(&mut self, ench: RemoteEnchant) {
        if let Some(edits) = self.remote_edits.as_mut() {
            edits.sync.ench = ench;
        }
    }

    /// 联机时把一次铭刻附魔发给服务端，结果随背包回来；单机返回假。
    pub fn send_enchant_op(&mut self, op: &mw_actions::enchant::EnchantOp) -> bool {
        if self.remote_edits.is_none() {
            return false;
        }
        self.push_remote_use(RemoteCmd::Enchant(op.clone()));
        true
    }

    /// 记下主手和护甲上磁引铭刻的拾取半径。
    pub(crate) fn note_remote_magnet(&mut self, survival: Option<&Survival<'_>>) {
        let radius = survival.map_or(0, |s| s.inv.max_magnet_radius(s.items, false, [false; 4]));
        let bag = survival.map(|s| super::bag::Pickup::of(s.items, s.inv));
        if let Some(edits) = self.remote_edits.as_mut() {
            edits.sync.magnet = f32::from(radius);
            edits.sync.bag = bag.unwrap_or_default();
        }
    }
}
