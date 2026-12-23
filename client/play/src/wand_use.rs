//! 单机手持谐导棒的右键：在充谐台上充谐、装棒头，修补装备，催长作物。
//! 算哪几格换成什么在 `mw_sandbox::wand`，与服务端同一份。

use crate::game::VoxelGame;
use crate::output::FrameOutput;
use crate::survival::{Mode, Survival};
use mw_player::FrameInput;
use mw_sandbox::wand::{self, Edit};
use mw_world::{BlockPos, BlockRegistry};

fn apply(survival: &mut Survival<'_>, edits: &[Edit]) {
    for e in edits {
        survival.inv.inv.set(e.slot, e.stack);
    }
}

/// 手持搬运棒头点有东西的箱子：扣 1 流，把周围的同种掉落物排进一次吸取。
fn gather(game: &mut VoxelGame, survival: &mut Survival<'_>, pos: BlockPos, slot: usize) -> bool {
    let Some(edit) = wand::spend(survival.items, &survival.inv.inv, slot, wand::Focus::Gather)
    else {
        return false;
    };
    let queued = game.gather_into(pos, survival.items);
    if queued {
        apply(survival, &[edit]);
    }
    queued
}

/// 本帧右键且手持谐导棒或棒头：充谐台上充谐、装棒头；别处用修补棒头修装备。
pub(crate) fn wand_use(
    game: &mut VoxelGame,
    input: &FrameInput,
    survival: &mut Survival<'_>,
    out: &mut FrameOutput,
) {
    let Some(hit) = out.target.filter(|_| input.use_pressed) else {
        return;
    };
    let Some(held) = survival.inv.held() else {
        return;
    };
    if !wand::is_wand_item(&survival.items.get(held.item).key) {
        return;
    }
    let pos = BlockPos::new(hit.cell.x, hit.cell.y, hit.cell.z);
    let slot = survival.inv.selected;
    let at_charger = game
        .block(pos)
        .and_then(|id| game.registry.def(id))
        .is_some_and(|d| d.name == mw_packs::CHARGER_BLOCK);
    if !at_charger {
        if gather(game, survival, pos, slot) {
            // 搬运棒头点箱子是搬运，不开箱。
            out.chest = None;
            out.opened = None;
            return;
        }
        // 开着窗口的右键不修东西。
        if out.chest.is_some() || out.furnace.is_some() || out.tank.is_some() || out.bench {
            return;
        }
        if let Some(edits) = wand::mend(survival.items, &survival.inv.inv, slot) {
            apply(survival, &edits);
        }
        return;
    }
    // 手持棒或棒头时不开页面。
    out.tank = None;
    out.opened = None;
    if let Some(mut edits) = wand::install(survival.items, &survival.inv.inv, slot) {
        // 创造模式装棒头不扣手里的棒头。
        if survival.mode == Mode::Creative {
            edits[1].stack = survival.inv.inv.get(slot);
        }
        apply(survival, &edits);
        return;
    }
    let charged = game
        .charger_stock(pos)
        .and_then(|stock| wand::charge(survival.items, &survival.inv.inv, slot, stock));
    let Some((edit, [a, b, c, d])) = charged else {
        out.notices
            .push("台上没有能收的谐质，或没有可装棒头的棒。".into());
        return;
    };
    let args = format!("{a} {b} {c} {d}");
    if game
        .site_command(mw_packs::CHARGER_ID, "take", pos, &args)
        .is_ok()
    {
        apply(survival, &[edit]);
    }
}
