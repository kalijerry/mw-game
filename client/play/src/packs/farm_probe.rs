//! 土壤探针右键耕地或作物：在提示栏报这块地的读数。
use crate::i18n::{tr, tr_args};
use crate::pack_ctx::{InteractionOutcome, PackContext};
use crate::packs::farm_data::ClientGrid;
use crate::packs::farm_ops::env_of;
use mw_mod_farm::host::{FarmHost, Stall};
use mw_world::BlockPos;

pub(super) fn probe(
    host: &mut FarmHost,
    ground: BlockPos,
    ctx: &mut PackContext<'_>,
) -> InteractionOutcome {
    let grid = ClientGrid {
        world: ctx.world,
        registry: ctx.registry,
    };
    let Some(r) = host.probe(&grid, env_of(ctx), ground, ctx.now_ms) else {
        return InteractionOutcome::Ignored;
    };
    let nutrient = r.nutrient.to_string();
    let moist = tr(if r.moist {
        "play.farm.probe.moist"
    } else {
        "play.farm.probe.dry"
    });
    let light = tr(if r.lit {
        "play.farm.probe.lit"
    } else {
        "play.farm.probe.dark"
    });
    let args = [
        ("nutrient", nutrient.as_str()),
        ("moist", moist.as_str()),
        ("light", light.as_str()),
    ];
    let mut text = tr_args("play.farm.probe.reading", &args);
    if let Some(stall) = r.stall {
        text.push_str(&tr(match stall {
            Stall::Dry => "play.farm.probe.stall_dry",
            Stall::Dark => "play.farm.probe.stall_dark",
            Stall::Nutrient => "play.farm.probe.stall_nutrient",
            Stall::Climate => "play.farm.probe.stall_climate",
            Stall::Substrate => "play.farm.probe.stall_substrate",
        }));
    }
    ctx.notice(text);
    InteractionOutcome::Consumed
}
