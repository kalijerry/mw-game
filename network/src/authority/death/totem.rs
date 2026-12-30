//! 从权威手槽规划图腾扣除，与保护后的体征一起提交。

use super::AuthorityState;
use crate::authority::chests::portable_storage::res_key;
use anyhow::{Context, Result};
use mw_mod_player::{Op, PlayerCore, PlayerStage};
use mw_mod_vitals::{Hit, TotemHand, VitalsRec, VitalsStage};
use mw_session::PlayerId;

impl AuthorityState {
    pub(super) fn plan_totem(
        &self,
        player: PlayerId,
        core: &PlayerCore,
        before: &VitalsRec,
        hit: Hit,
        vitals: &mut VitalsStage,
    ) -> Result<Option<PlayerStage>> {
        let bag = core.active();
        let reg = self.players.registry();
        let Some(totem) = reg.id("undying_totem") else {
            return Ok(None);
        };
        let main = bag.held().filter(|stack| stack.item == totem);
        let off = bag.off_held().filter(|stack| stack.item == totem);
        let hands = (main.is_some(), off.is_some());
        let op = match vitals.protect_lethal_hit(player.0, before, hit, hands) {
            Some(TotemHand::Main) => Op::TakeSlot {
                slot: u16::try_from(bag.selected)?,
                key: res_key(reg, main.context("main hand totem missing")?),
                count: 1,
            },
            Some(TotemHand::Off) => Op::TakeOff {
                key: res_key(reg, off.context("off hand totem missing")?),
                count: 1,
            },
            None => return Ok(None),
        };
        self.players.plan(player, op, None).map(Some)
    }
}
