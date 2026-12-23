//! 单机的箭：出手生成台账个体，逐帧飞行，射中后落到敌怪、牲畜或地上。
//! 弹道和结算在 `mw_mod_combat::host`（与服务端共用）。

use crate::bow::ShotRequest;
use crate::pack_ctx::{PackContext, PackEvent};
use crate::packs::combat_data::{HOUND_KIND, MOB_KINDS};
use crate::packs::combat_hit::{finish_kill, PendingDrop};
use mw_mod_combat::host::{
    arrow_item, shot_target, CombatHost, Flight, ShotEnd, ShotTarget, Strike, ARROW_KIND,
};
use mw_runtime::local::Interval;
use mw_world::{BlockAccess, BlockPos, BlockRegistry};

/// 出手：宿主点头就在台账里放一支箭，返回是否射出去了。
pub(super) fn shoot(host: &mut CombatHost, shot: &ShotRequest, ctx: &mut PackContext<'_>) -> bool {
    let Some((arrow, pose)) = host.loose(
        ctx.now_ms,
        0,
        shot.launcher,
        shot.tier,
        shot.held_ms,
        shot.eye_mm,
        shot.dir,
    ) else {
        return false;
    };
    let Some(id) = ctx.actors.spawn_kind(ARROW_KIND, pose.pos_mm, None) else {
        return false;
    };
    ctx.actors.set_pose(id, pose);
    host.track_arrow(id, arrow);
    true
}

/// 能被射中的：敌怪、工作犬和牲畜。
fn targets(ctx: &PackContext<'_>) -> Vec<ShotTarget> {
    ctx.actors
        .active()
        .filter(|r| {
            ctx.actors.kind_name(r.kind).is_some_and(|k| {
                MOB_KINDS.contains(&k) || k == HOUND_KIND || k.starts_with("base:animal_")
            })
        })
        .filter_map(|r| Some(shot_target(r.id, &r.pose, &ctx.actors.spec(r.kind)?)))
        .collect()
}

/// 推进这一帧的箭。读档后没人认领的箭个体在这里清掉。
pub(super) fn step(
    host: &mut CombatHost,
    time: Interval,
    pending: &mut Vec<PendingDrop>,
    ctx: &mut PackContext<'_>,
) {
    let stray: Vec<u64> = ctx
        .actors
        .active()
        .filter(|r| ctx.actors.kind_name(r.kind) == Some(ARROW_KIND) && !host.tracks_arrow(r.id))
        .map(|r| r.id)
        .collect();
    for id in stray {
        ctx.actors.remove(id);
    }
    release(host, time.to.saturating_sub(time.from), ctx);
    if !host.arrows_in_flight() {
        return;
    }
    let targets = targets(ctx);
    let flights = {
        let (world, registry) = (&*ctx.world, ctx.registry);
        let solid = |c: [mw_runtime::Coord; 3]| {
            // 还没载入的地方当作挡住，箭不会穿进去。
            world
                .block(BlockPos::new(c[0], c[1], c[2]))
                .is_none_or(|b| registry.is_solid(b))
        };
        host.fly_arrows(time.to.saturating_sub(time.from), &solid, &targets)
    };
    for flight in flights {
        match flight.end {
            None => {
                ctx.actors.set_pose(flight.actor_id, flight.pose);
            }
            Some(end) => {
                if matches!(end, ShotEnd::Block { .. }) {
                    ctx.actors.set_pose(flight.actor_id, flight.pose);
                } else {
                    ctx.actors.remove(flight.actor_id);
                }
                land(host, &flight, end, pending, ctx);
            }
        }
    }
}

/// 插着的箭到时或有人来取，就换成地上的一支箭。
fn release(host: &mut CombatHost, dt_ms: u64, ctx: &mut PackContext<'_>) {
    if !host.arrows_stuck() {
        return;
    }
    let feet = ctx.player_pos.to_array().map(|v| (v * 1_000.0) as _);
    let gone = {
        let (world, registry) = (&*ctx.world, ctx.registry);
        // 没载入的地方当作还在，免得走远了箭自己掉下来。
        let solid = |c: [mw_runtime::Coord; 3]| {
            world
                .block(BlockPos::new(c[0], c[1], c[2]))
                .is_none_or(|b| registry.is_solid(b))
        };
        host.release_stuck(dt_ms, &solid, &[feet])
    };
    for (actor_id, arrow) in gone {
        ctx.actors.remove(actor_id);
        let at = arrow.shot.pos_mm.map(|v| v.div_euclid(1_000));
        let pos = BlockPos::new(at[0], at[1], at[2]);
        let _ = ctx.drop_by_key(pos, arrow_item(arrow.tier), 1);
    }
}

fn land(
    host: &mut CombatHost,
    flight: &Flight,
    end: ShotEnd,
    pending: &mut Vec<PendingDrop>,
    ctx: &mut PackContext<'_>,
) {
    let id = match end {
        ShotEnd::Target { id, .. } => id,
        ShotEnd::Block { cell, .. } => {
            ctx.emit(PackEvent::ArrowInBlock {
                pos: BlockPos::new(cell[0], cell[1], cell[2]),
            });
            return;
        }
        ShotEnd::Expired => return,
    };
    let Some(rec) = ctx.actors.record(id) else {
        return;
    };
    let now = ctx.now_ms;
    match ctx.actors.kind_name(rec.kind) {
        Some(k) if MOB_KINDS.contains(&k) => {
            host.player_struck(now, 0);
            let (strike, pushed) = host.arrow_strike(now, id, &rec.pose, &flight.arrow);
            match strike {
                Strike::Void | Strike::Immune => {}
                Strike::Hit => {
                    ctx.actors.hurt(id);
                    if let Some(pose) = pushed {
                        ctx.actors.set_pose(id, pose);
                    }
                }
                Strike::Killed {
                    loot,
                    powder,
                    affixes,
                } => {
                    ctx.actors.hurt(id);
                    finish_kill(id, &rec.pose, loot, powder, affixes, pending, ctx);
                }
            }
        }
        Some(HOUND_KIND) => {
            if host.hurt_hound(now, id) {
                ctx.actors.hurt(id);
            }
        }
        // 牲畜归畜牧包管，按打猎处理。
        Some(_) => ctx.emit(PackEvent::Shot { actor_id: id }),
        None => {}
    }
}
