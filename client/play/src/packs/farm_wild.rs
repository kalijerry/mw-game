//! 单机的野生植物采集与移栽；判定在 `mw-mod-farm`。

use crate::pack_ctx::{InteractionOutcome, PackContext};
use mw_mod_farm::host::{
    broken_yield, dug_seed, gathered_block, FarmHost, WildPlantKind, BERRY_BUSH, BERRY_BUSH_PICKED,
    FIBER_GRASS, FIBER_GRASS_CUT, RESIN_LOG,
};
use mw_world::{BlockAccess, BlockPos, BlockRegistry, AIR};

/// 右键采一次；还没长回来时不动。
pub(crate) fn gather(
    host: &mut FarmHost,
    kind: WildPlantKind,
    pos: BlockPos,
    ctx: &mut PackContext<'_>,
) -> InteractionOutcome {
    let next = match gathered_block(kind) {
        Some(name) => match ctx.registry.lookup(name) {
            Some(id) => Some(id),
            None => return InteractionOutcome::Ignored,
        },
        None => None,
    };
    if !ctx.world.may_edit(pos) {
        return InteractionOutcome::Ignored;
    }
    let Some(drops) = host.gather(pos, kind, ctx.now_ms, ctx.seed) else {
        return InteractionOutcome::Ignored;
    };
    if let Some(id) = next {
        ctx.commit_block(pos, id);
    }
    for (item, n) in drops {
        let _ = ctx.drop_by_key(pos, item, n);
    }
    InteractionOutcome::Consumed
}

/// 移栽铲挖走整丛，得一袋种子。
pub(crate) fn dig(
    host: &mut FarmHost,
    kind: WildPlantKind,
    pos: BlockPos,
    ctx: &mut PackContext<'_>,
) -> InteractionOutcome {
    let name = ctx
        .world
        .block(pos)
        .and_then(|b| ctx.registry.def(b).map(|d| d.name.clone()));
    if !ctx.commit_block(pos, AIR) {
        return InteractionOutcome::Ignored;
    }
    host.remove_wild(pos);
    if let Some((item, n)) = name.as_deref().and_then(broken_yield) {
        let _ = ctx.drop_by_key(pos, item, n);
    }
    let _ = ctx.drop_by_key(pos, dug_seed(kind), 1);
    InteractionOutcome::Consumed
}

/// 准星指着野生植物时的一句说明。
pub(crate) fn wild_hint(block: &str) -> Option<&'static str> {
    match block {
        BERRY_BUSH => Some("play.farm.bush_ripe"),
        BERRY_BUSH_PICKED => Some("play.farm.bush_picked"),
        FIBER_GRASS => Some("play.farm.fiber_ripe"),
        FIBER_GRASS_CUT => Some("play.farm.fiber_cut"),
        RESIN_LOG => Some("play.farm.resin"),
        _ => None,
    }
}
