//! 把带出的格子并进点中那格已经核对过的挖掘差量：磨损、清方块、掉落，一次提交。

use crate::base::brk::{check_drops, check_terrain};
use crate::base::tools::{harvest_outcome, held_mining_tool, HarvestOutcome};
use crate::base::{BasePlans, BaseStages, BaseViews};
use crate::enchant::{plan_dig, DigState, DigTuning, DigWorld};
use mw_gear::vein_shape_mining::DEFAULT_LOW_DURABILITY_RESERVE;
use mw_mod_drops::DropsDomain;
use mw_mod_player::{Op, Plan, PlayerDomain};
use mw_mod_terrain::{BreakSpec, TerrainDomain};
use mw_runtime::action::Domain;
use mw_world::{Coord, ToolKind};

/// 一次连锁要带出的部分。
#[derive(Clone, Copy, Debug)]
pub struct Request<'a> {
    /// 挖掘的玩家。
    pub player: u64,
    /// 点中的格子。
    pub origin: [Coord; 3],
    /// 挖掘方式，同 `Action::Break` 的 `face`。
    pub face: u8,
    /// [`super::select`] 选出的格子，按顺序挖。
    pub cells: &'a [[Coord; 3]],
    /// 点中那格按铭刻算出的耐久；没有生效的铭刻是 `None`。
    pub spent: Option<u32>,
    /// 挖掘所在世界。
    pub world: &'a DigWorld,
}

/// 实际带出的一格。
#[derive(Clone, Debug)]
pub struct Extended {
    /// 格子坐标。
    pub pos: [Coord; 3],
    /// 这一格套用的铭刻。
    pub tuning: Option<DigTuning>,
}

/// 点中的方块能连锁，且手上的工具采得到它。工具不对时只挖一格，免得成片毁矿。
pub fn eligible(views: &BaseViews<'_>, player: u64, origin: [Coord; 3]) -> bool {
    eligible_spec(views, player, origin).is_some()
}

fn eligible_spec(views: &BaseViews<'_>, player: u64, origin: [Coord; 3]) -> Option<BreakSpec> {
    let spec = views
        .terrain
        .block(origin)
        .and_then(|b| views.terrain.break_spec(b))?;
    (super::chains(&spec.name)
        && matches!(
            harvest_outcome(views, player, &spec, 0),
            HarvestOutcome::Harvest | HarvestOutcome::Creative
        ))
    .then_some(spec)
}

/// 按顺序带出格子，工具耐久用尽、地面掉落放满或某格挖不动就停在那里。
///
/// `views` 是提交前的视图，`stages` 是点中那格已经算好的差量。返回实际带出的格子。
pub fn extend(
    views: &BaseViews<'_>,
    req: Request<'_>,
    dig: &mut DigState,
    stages: &mut BaseStages,
) -> Vec<Extended> {
    let Some(spec) = eligible_spec(views, req.player, req.origin) else {
        return Vec::new();
    };
    let creative = views.creative(req.player);
    let kind = views.terrain.block(req.origin);
    let reg = views.player.registry();
    let held = views.held(req.player);
    let needed = if super::is_ore(&spec.name) {
        Some(ToolKind::Pickaxe)
    } else if super::is_log(&spec.name) {
        Some(ToolKind::Axe)
    } else {
        None
    };
    let guarded = needed.is_some() && !creative;
    if let Some(needed) = needed.filter(|_| guarded) {
        if req.cells.is_empty()
            || !held_mining_tool(views, req.player).is_some_and(|tool| tool.kind.serves(needed))
        {
            return Vec::new();
        }
    }
    let reserve = if guarded {
        DEFAULT_LOW_DURABILITY_RESERVE
    } else {
        0
    };
    let extra = match creative {
        true => 0,
        false => super::extra_wear(held.map(|h| reg.get(h.item).key.as_str())),
    };
    let origin_wear = req.spent.unwrap_or(1).saturating_add(extra);
    let mut durability = held
        .filter(|h| !creative && (guarded || reg.get(h.item).tool.is_some()))
        .and_then(|h| reg.tool_durability(h))
        .map(|(left, _)| left.saturating_sub(origin_wear));
    if guarded && !durability.is_some_and(|left| left >= reserve) {
        return Vec::new();
    }

    // 矿石及原木连锁至少实际带出一格，才补扣点中格的额外磨损。
    let mut origin_extra = None;
    if extra > 0 {
        let plan = Plan {
            player: req.player,
            op: Op::WearHeld { amount: extra },
        };
        let mut next = stages.player.clone();
        match PlayerDomain::apply(views.player, &mut next, &plan) {
            Ok(()) if guarded => origin_extra = Some(next),
            Ok(()) => stages.player = next,
            Err(_) if guarded => return Vec::new(),
            Err(_) => {}
        }
    }

    let mut done = Vec::new();
    for &pos in req.cells {
        if durability == Some(0) || views.terrain.block(pos) != kind {
            break;
        }
        let mut next_dig = *dig;
        let tuning = plan_dig(views, req.player, pos, req.world, &mut next_dig);
        let wear = tuning.as_ref().map_or(1, |t| t.wear).saturating_add(extra);
        if guarded && durability.is_some_and(|left| left < wear.saturating_add(reserve)) {
            break;
        }
        let mut plans = BasePlans::default();
        let checked = check_terrain(views, req.player, pos, req.face, &mut plans).and_then(|_| {
            check_drops(
                views,
                req.player,
                pos,
                req.face,
                tuning.as_ref(),
                &mut plans,
            )
        });
        let drops = plans.drops.iter().chain(&plans.extra_drops);
        let piles = stages.drops.spawns().len() + drops.clone().count();
        if checked.is_err() || piles as u64 > u64::from(views.drops.room()) {
            break;
        }
        let mut next = stages.clone();
        if let Some(player) = origin_extra.take() {
            next.player = player;
        }
        let mut ok = plans.terrain.as_ref().is_some_and(|plan| {
            TerrainDomain::apply(views.terrain, &mut next.terrain, plan).is_ok()
        });
        for plan in drops {
            ok &= DropsDomain::apply(views.drops, &mut next.drops, plan).is_ok();
        }
        if durability.is_some() && wear > 0 {
            let plan = Plan {
                player: req.player,
                op: Op::WearHeld { amount: wear },
            };
            ok &= PlayerDomain::apply(views.player, &mut next.player, &plan).is_ok();
        }
        if !ok {
            break;
        }
        *stages = next;
        *dig = next_dig;
        durability = durability.map(|left| left.saturating_sub(wear));
        done.push(Extended { pos, tuning });
    }
    done
}
