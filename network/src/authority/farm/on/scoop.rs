//! 取巢勺：与单机同一份冷却和蜂的物品规则，蜂巢留在原地。
use super::plan::{bp, player_stage};
use super::plant_plan::PlantCtx;
use anyhow::{anyhow, bail, Result};
use mw_mod_husbandry::{wild_bees, wild_hive_species};
use mw_mod_player::Op;
use mw_runtime::action::ResKey;

pub(super) fn scoop(ctx: PlantCtx<'_, '_>) -> Result<bool> {
    let Some(species) = wild_hive_species(ctx.name) else {
        return Ok(false);
    };
    // 还在恢复就整条拒绝：返回 false 会落到徒手收巢，把巢拆掉。
    let Ok(drones) = ctx.draft.scoop_hive(bp(ctx.pos), ctx.now) else {
        bail!("hive is still recovering");
    };
    let registry = ctx.views.player.registry();
    let ops = wild_bees(registry, species)
        .map_err(|e| anyhow!(e))?
        .into_iter()
        .zip([1, u32::from(drones)])
        .map(|(stack, count)| {
            let data = stack
                .data
                .and_then(|d| registry.try_item_data(d))
                .map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
                .unwrap_or_default();
            Op::Give {
                key: ResKey::new(registry.get(stack.item).key.clone(), data),
                count,
            }
        })
        .collect();
    ctx.stages.player = player_stage(ctx.views, ctx.player, ops)?;
    Ok(true)
}
