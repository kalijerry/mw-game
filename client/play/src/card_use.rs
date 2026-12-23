//! 单机拿布局预设卡右键机械臂。规则在 `mw_sandbox::layout_card`，与服务端同一份。

use crate::game::VoxelGame;
use crate::output::FrameOutput;
use crate::survival::Survival;
use mw_player::FrameInput;
use mw_sandbox::layout_card::{self, CardUse};
use mw_world::BlockPos;

/// 本帧右键且手持预设卡点着机械臂：记卡、套用或擦卡。
pub(crate) fn card_use(
    game: &mut VoxelGame,
    input: &FrameInput,
    survival: &mut Survival<'_>,
    out: &mut FrameOutput,
) {
    let Some(hit) = out.target.filter(|_| input.use_pressed) else {
        return;
    };
    let pos = BlockPos::new(hit.cell.x, hit.cell.y, hit.cell.z);
    let is_card = survival
        .inv
        .held()
        .is_some_and(|s| layout_card::is_card(&survival.items.get(s.item).key));
    if !is_card {
        return;
    }
    let Some((takes, recipe)) = game.arm_card(pos) else {
        return;
    };
    // 手持卡时不开页面。
    out.tank = None;
    out.opened = None;
    let slot = survival.inv.selected;
    let used = takes
        .then(|| layout_card::use_card(survival.items, &survival.inv.inv, slot, recipe))
        .flatten();
    let note = match used {
        None => "play.arm_card.tier_low",
        Some(CardUse::Nothing) => "play.arm_card.empty_arm",
        Some(CardUse::Save(edit, _)) => {
            survival.inv.inv.set(edit.slot, edit.stack);
            "play.arm_card.saved"
        }
        Some(CardUse::Clear(edit)) => {
            survival.inv.inv.set(edit.slot, edit.stack);
            "play.arm_card.cleared"
        }
        Some(CardUse::Load(id)) => {
            let args = id.as_str();
            match game.site_command(mw_packs::ARM_ID, "recipe", pos, args) {
                Ok(_) => "play.arm_card.applied",
                Err(_) => "play.arm_card.failed",
            }
        }
    };
    out.notices.push(crate::i18n::tr(note));
}
