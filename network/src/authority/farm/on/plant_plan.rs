//! 树苗、自然植物与堆肥催熟的计划与拆除同步，从 `plan.rs` 拆出以控制单文件行数。

use super::plan::{bp, player_stage};
use crate::authority::chat_hub::ChatHub;
use anyhow::{bail, Context, Result};
use mw_actions::base::{BaseStages, BaseViews};
use mw_coord::Coord;
use mw_mod_farm::host::{
    broken_yield, crop_stage_of, dig_kind, dug_seed, gathered_block, is_sapling_block, seed_data,
    CompostResult, Env, FarmHost, Grid, UseKind, WildPlantKind, COMPOST, CROP_STICK_BLOCK,
    FARMLAND_BLOCK, TRAITS_KEY,
};
use mw_mod_player::{Op, PlayerStage};
use mw_runtime::action::ResKey;
use mw_session::PlayerId;
use mw_world::{BlockId, BlockPos, AIR};

/// `plan_use` 传给植物交互助手的只读与可变上下文。
pub(super) struct PlantCtx<'a, 'b> {
    /// 给本人发读数用。
    pub(super) chat: &'a mut ChatHub,
    pub views: &'a BaseViews<'b>,
    pub block_names: &'a [String],
    pub stages: &'a mut BaseStages,
    pub draft: &'a mut FarmHost,
    pub grid: &'a dyn Grid,
    pub env: Env<'a>,
    pub player: PlayerId,
    pub creative: bool,
    pub pos: [Coord; 3],
    pub name: &'a str,
    pub now: u64,
    /// 用催长棒头催熟时扣谐的那一步，代替扣堆肥。
    pub wand: Option<Op>,
}

/// 作物和树苗挡不住视线：否则一块田里前排种下后，后排既种不了也收不到。
pub(super) fn is_plant(views: &BaseViews<'_>, names: &[String], pos: [Coord; 3]) -> bool {
    let name = views
        .terrain
        .block(pos)
        .and_then(|b| names.get(b.0 as usize));
    name.is_some_and(|n| crop_stage_of(n).is_some() || is_sapling_block(n))
}

fn take_one(
    views: &BaseViews<'_>,
    player: PlayerId,
    creative: bool,
    item: &str,
) -> Result<PlayerStage> {
    let ops = if creative {
        Vec::new()
    } else {
        vec![Op::Take {
            key: ResKey::plain(item.to_owned()),
            count: 1,
        }]
    };
    player_stage(views, player, ops)
}

/// 拆除目标是否属于农耕或受跟踪植物（耕地、作物、树苗、自然植物）。
pub(super) fn is_tracked_break(name: &str) -> bool {
    name == FARMLAND_BLOCK
        || name == CROP_STICK_BLOCK
        || dig_kind(name).is_some()
        || crop_stage_of(name).is_some()
        || is_sapling_block(name)
        || WildPlantKind::from_block(name).is_some()
}

/// 拆除树苗或自然植物后撤销宿主跟踪；返回 `true` 表示已处理。
pub(super) fn remove_plant(host: &mut FarmHost, pos: BlockPos, name: &str) -> bool {
    if is_sapling_block(name) {
        host.remove_sapling(pos);
        true
    } else if WildPlantKind::from_block(name).is_some() {
        host.remove_wild(pos);
        true
    } else {
        false
    }
}

/// 处理树苗、自然植物、堆肥与收获交互。返回 `false` 表示当前条件不适用，不应消耗物品。
pub(super) fn apply_plant_use(ctx: PlantCtx<'_, '_>, kind: UseKind) -> Result<bool> {
    match kind {
        UseKind::PlantSapling(sapling) => plant_sapling(ctx, sapling),
        UseKind::PlantWild(wild) => plant_wild(ctx, wild),
        UseKind::Feed => feed_crop(ctx),
        UseKind::Water => water(ctx),
        UseKind::Probe => super::probe::probe(ctx),
        #[cfg(feature = "husbandry")]
        UseKind::Scoop => super::scoop::scoop(ctx),
        #[cfg(not(feature = "husbandry"))]
        UseKind::Scoop => Ok(false),
        UseKind::FeedSapling => feed_sapling(ctx),
        UseKind::FeedWild => feed_wild(ctx),
        UseKind::Harvest => harvest_crop(ctx),
        UseKind::Gather(wild) => gather(ctx, wild),
        UseKind::Dig(wild) => dig(ctx, wild),
        UseKind::Till | UseKind::Plant(_) | UseKind::PlaceStick => Ok(false),
    }
}

/// 上面被占时返回 `false`，理由同 [`plant_wild`]。
fn plant_sapling(ctx: PlantCtx<'_, '_>, sapling: &str) -> Result<bool> {
    let above = [ctx.pos[0], ctx.pos[1] + 1, ctx.pos[2]];
    if ctx.views.terrain.block(above) != Some(AIR) {
        return Ok(false);
    }
    let block = ctx
        .block_names
        .iter()
        .position(|n| n == sapling)
        .context("sapling block missing")?;
    let item = sapling.strip_prefix("base:").unwrap_or(sapling);
    ctx.stages.player = take_one(ctx.views, ctx.player, ctx.creative, item)?;
    ctx.draft
        .plant_sapling_seeded(bp(above), ctx.now, ctx.env.seed);
    ctx.stages.terrain.set(above, BlockId(block as u32));
    Ok(true)
}

/// 挂不上去或立不住时返回 `false`：同单机，交给基础规则当普通方块放在点中面的旁边。
fn plant_wild(ctx: PlantCtx<'_, '_>, kind: WildPlantKind) -> Result<bool> {
    let target = match kind {
        WildPlantKind::Cactus | WildPlantKind::Reed => [ctx.pos[0], ctx.pos[1] + 1, ctx.pos[2]],
        WildPlantKind::Vine => [ctx.pos[0], ctx.pos[1] - 1, ctx.pos[2]],
        // 采集类没有对应的手持种法。
        WildPlantKind::Berry | WildPlantKind::Fiber | WildPlantKind::Resin => {
            bail!("not plantable")
        }
    };
    if ctx.views.terrain.block(target) != Some(AIR) {
        return Ok(false);
    }
    let block = ctx
        .block_names
        .iter()
        .position(|n| n == kind.block_name())
        .context("wild plant block missing")?;
    ctx.stages.player = take_one(ctx.views, ctx.player, ctx.creative, kind.item_key())?;
    ctx.draft
        .plant_wild(bp(target), kind, ctx.now, ctx.env.seed);
    ctx.stages.terrain.set(target, BlockId(block as u32));
    Ok(true)
}

fn gather(ctx: PlantCtx<'_, '_>, kind: WildPlantKind) -> Result<bool> {
    let pos = bp(ctx.pos);
    let Some(drops) = ctx.draft.gather(pos, kind, ctx.now, ctx.env.seed) else {
        return Ok(false);
    };
    let ops = drops.into_iter().map(|(item, count)| Op::Give {
        key: ResKey::plain(item.to_owned()),
        count,
    });
    ctx.stages.player = player_stage(ctx.views, ctx.player, ops.collect())?;
    if let Some(name) = gathered_block(kind) {
        let block = super::plan::block_id(ctx.block_names, name)?;
        ctx.stages.terrain.set(ctx.pos, BlockId(block));
    }
    Ok(true)
}

fn dig(ctx: PlantCtx<'_, '_>, kind: WildPlantKind) -> Result<bool> {
    let mut ops = vec![Op::Give {
        key: ResKey::plain(dug_seed(kind).to_owned()),
        count: 1,
    }];
    if let Some((item, count)) = broken_yield(ctx.name) {
        ops.push(Op::Give {
            key: ResKey::plain(item.to_owned()),
            count,
        });
    }
    ctx.stages.player = player_stage(ctx.views, ctx.player, ops)?;
    ctx.draft.remove_wild(bp(ctx.pos));
    ctx.stages.terrain.set(ctx.pos, AIR);
    Ok(true)
}

fn feed_crop(ctx: PlantCtx<'_, '_>) -> Result<bool> {
    let down = if crop_stage_of(ctx.name).is_some() {
        1
    } else {
        0
    };
    let ground = bp([ctx.pos[0], ctx.pos[1] - down, ctx.pos[2]]);
    ctx.draft.refresh(ctx.grid, ctx.env, ground, ctx.now);
    let (used, boost) = ctx.draft.feed_seeded(ground, ctx.now, ctx.env.seed);
    if !used && boost == CompostResult::NotApplicable {
        return Ok(false);
    }
    ctx.stages.player = match ctx.wand {
        Some(op) if !ctx.creative => player_stage(ctx.views, ctx.player, vec![op])?,
        Some(_) => PlayerStage::default(),
        None => take_one(ctx.views, ctx.player, ctx.creative, COMPOST)?,
    };
    Ok(true)
}

fn water(ctx: PlantCtx<'_, '_>) -> Result<bool> {
    let down = if crop_stage_of(ctx.name).is_some() {
        1
    } else {
        0
    };
    let ground = bp([ctx.pos[0], ctx.pos[1] - down, ctx.pos[2]]);
    ctx.draft.refresh(ctx.grid, ctx.env, ground, ctx.now);
    Ok(ctx.draft.water_around(ground, ctx.now))
}

fn feed_sapling(ctx: PlantCtx<'_, '_>) -> Result<bool> {
    if ctx.draft.feed_sapling(bp(ctx.pos), ctx.now, ctx.env.seed) == CompostResult::NotApplicable {
        return Ok(false);
    }
    ctx.stages.player = take_one(ctx.views, ctx.player, ctx.creative, COMPOST)?;
    Ok(true)
}

fn feed_wild(ctx: PlantCtx<'_, '_>) -> Result<bool> {
    if ctx.draft.feed_wild(bp(ctx.pos), ctx.now, ctx.env.seed) == CompostResult::NotApplicable {
        return Ok(false);
    }
    ctx.stages.player = take_one(ctx.views, ctx.player, ctx.creative, COMPOST)?;
    Ok(true)
}

fn harvest_crop(ctx: PlantCtx<'_, '_>) -> Result<bool> {
    let below = [ctx.pos[0], ctx.pos[1] - 1, ctx.pos[2]];
    if ctx.draft.cell(bp(below)).is_none_or(|c| c.state.is_none()) {
        return Ok(false);
    }
    ctx.draft.refresh(ctx.grid, ctx.env, bp(below), ctx.now);
    let Some(crop) = ctx.draft.crop_at(bp(below)) else {
        return Ok(false);
    };
    let traits = ctx.draft.traits_at(bp(below));
    let Some(drops) = ctx
        .draft
        .harvest_with_drops(bp(below), ctx.env.seed, ctx.now)
    else {
        return Ok(false);
    };
    let mut ops = Vec::new();
    if drops.produce > 0 {
        ops.push(Op::Give {
            key: ResKey::plain(crop.produce.to_owned()),
            count: drops.produce,
        });
    }
    if let Some(t) = traits {
        let substrate = below[1]
            .checked_sub(1)
            .and_then(|y| ctx.views.terrain.block([below[0], y, below[2]]))
            .and_then(|id| ctx.block_names.get(id.0 as usize));
        let ground = substrate.map(String::as_str);
        if let Some(dust) = mw_mod_farm::host::mineral_fiber(crop.id, t, ground) {
            ops.push(Op::Give {
                key: ResKey::plain(dust.to_owned()),
                count: 1,
            });
        }
    }
    if drops.seeds > 0 {
        ops.push(Op::Give {
            key: ResKey::new(
                crop.seed,
                traits
                    .and_then(seed_data)
                    .map(|v| vec![(TRAITS_KEY.to_owned(), v)])
                    .unwrap_or_default(),
            ),
            count: drops.seeds,
        });
    }
    ctx.stages.player = player_stage(ctx.views, ctx.player, ops)?;
    let first = super::plan::block_id(ctx.block_names, crop.blocks[0])?;
    ctx.stages.terrain.set(ctx.pos, BlockId(first));
    Ok(true)
}
