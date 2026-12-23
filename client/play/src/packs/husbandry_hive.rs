//! 右键野生蜂巢：蜂王和雄蜂各一只进背包，蜂巢消失。
use crate::pack_ctx::{InteractionOutcome, PackContext};
use mw_mod_husbandry::{wild_bees, wild_hive_species};
use mw_world::{BlockAccess, BlockPos, BlockRegistry, AIR};

/// `pos` 不是野生蜂巢时返回 `Ignored`。背包腾不出两格就提示，不动蜂巢。
pub(super) fn take_hive(pos: BlockPos, ctx: &mut PackContext<'_>) -> InteractionOutcome {
    // 取巢勺由农耕那边处理，不能把巢收走。
    if ctx.held_key() == Some("tool_hive_scoop") {
        return InteractionOutcome::Ignored;
    }
    let Some(species) = ctx
        .world
        .block(pos)
        .and_then(|b| ctx.registry.def(b))
        .and_then(|d| wild_hive_species(&d.name))
    else {
        return InteractionOutcome::Ignored;
    };
    let room = ctx
        .inv
        .as_ref()
        .is_some_and(|inv| inv.inv.slots().iter().filter(|s| s.is_none()).count() >= 2);
    if !room {
        ctx.notice(crate::i18n::tr("play.husbandry.hive_no_room"));
        return InteractionOutcome::Consumed;
    }
    let bees = match wild_bees(ctx.items, species) {
        Ok(bees) => bees,
        Err(e) => {
            ctx.notice(e);
            return InteractionOutcome::Consumed;
        }
    };
    if ctx.commit_block(pos, AIR) {
        if let Some(inv) = ctx.inv.as_deref_mut() {
            for stack in bees {
                let _ = inv.give(ctx.items, stack);
            }
        }
    }
    InteractionOutcome::Consumed
}
