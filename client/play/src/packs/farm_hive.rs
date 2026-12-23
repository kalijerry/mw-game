//! 取巢勺右键野生蜂巢：蜂王和几只雄蜂进背包，蜂巢留下。
use crate::pack_ctx::{InteractionOutcome, PackContext};
use mw_mod_farm::host::FarmHost;
use mw_world::BlockPos;

#[cfg(not(feature = "husbandry"))]
pub(super) fn scoop(_: &mut FarmHost, _: BlockPos, _: &mut PackContext<'_>) -> InteractionOutcome {
    InteractionOutcome::Ignored
}

#[cfg(feature = "husbandry")]
pub(super) fn scoop(
    host: &mut FarmHost,
    pos: BlockPos,
    ctx: &mut PackContext<'_>,
) -> InteractionOutcome {
    use mw_mod_husbandry::{wild_bees, wild_hive_species};
    use mw_world::{BlockAccess, BlockRegistry};
    let Some(species) = ctx
        .world
        .block(pos)
        .and_then(|b| ctx.registry.def(b))
        .and_then(|d| wild_hive_species(&d.name))
    else {
        return InteractionOutcome::Ignored;
    };
    // 蜂王一格，雄蜂最坏情况一只一格。
    let room = ctx.inv.as_ref().is_some_and(|inv| {
        let free = inv.inv.slots().iter().filter(|s| s.is_none()).count();
        free > usize::from(mw_mod_farm::host::SCOOP_DRONES)
    });
    if !room {
        ctx.notice(crate::i18n::tr("play.husbandry.hive_no_room"));
        return InteractionOutcome::Consumed;
    }
    let [queen, drone] = match wild_bees(ctx.items, species) {
        Ok(bees) => bees,
        Err(e) => {
            ctx.notice(e);
            return InteractionOutcome::Consumed;
        }
    };
    let drones = match host.scoop_hive(pos, ctx.now_ms) {
        Ok(n) => n,
        Err(left) => {
            let min = left.div_ceil(60_000).to_string();
            let text = crate::i18n::tr_args("play.farm.scoop_wait", &[("min", &min)]);
            ctx.notice(text);
            return InteractionOutcome::Consumed;
        }
    };
    if let Some(inv) = ctx.inv.as_deref_mut() {
        let _ = inv.give(ctx.items, queen);
        for _ in 0..drones {
            let _ = inv.give(ctx.items, drone);
        }
    }
    InteractionOutcome::Consumed
}
