//! 附着空间掉落物的跨空间拾取前置校验与舱壁遮挡判定。

use super::outer_pos_mm;
use crate::authority::act_views::{stack_of, DropsSnap};
use crate::authority::block_table::BlockTable;
use crate::authority::decks::{DeckCell, Decks};
use crate::authority::recovery::{Refusal, RefuseRule};
use crate::authority::state::AuthorityState;
use anyhow::{anyhow, bail, Result};
use mw_mod_drops::{DropLocation, DropsSnapshot, DROPS_ID};
use mw_runtime::action::{Pin, Scope};
use mw_session::PlayerId;
use mw_world::{BlockPos, Coord};

/// 检查空间内 `from` 到 `to` 直线是否被实心方块遮挡（步进采样）。
fn space_occluded(
    decks: &Decks,
    table: &BlockTable,
    space_id: u32,
    from: [f64; 3],
    to: [f64; 3],
    now_ms: u64,
) -> bool {
    let Some(deck) = decks.at(space_id, now_ms) else {
        return true;
    };
    let d = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
    let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    let steps = (len * 4.0).ceil() as i32;
    for i in 1..steps {
        let t = f64::from(i) / f64::from(steps);
        let p = BlockPos::new(
            (from[0] + d[0] * t).floor() as Coord,
            (from[1] + d[1] * t).floor() as Coord,
            (from[2] + d[2] * t).floor() as Coord,
        );
        match deck.cell(p) {
            DeckCell::Frame => return true,
            DeckCell::Block(id) if table.is_solid(id) => return true,
            DeckCell::Block(_) => {}
        }
    }
    false
}

/// 拾取前置校验：同空间隔离、可达距离、舱壁遮挡与外层授权坐标计算。
pub(in crate::authority) fn plan_pickup(
    st: &AuthorityState,
    player: PlayerId,
    drop_id: u64,
    expect_drop_rev: u64,
    expect: &mut Vec<Pin>,
) -> Result<(DropsSnap, [Coord; 3], [f64; 3])> {
    if expect_drop_rev != 0 {
        expect.push(Pin {
            scope: Scope::whole(DROPS_ID),
            rev: expect_drop_rev,
        });
    }
    let (rev, snapshot) = st
        .world
        .snapshot_of::<DropsSnapshot>(DROPS_ID)
        .ok_or_else(|| anyhow!("drops unavailable"))?;
    let view = snapshot
        .drops
        .binary_search_by_key(&drop_id, |d| d.id)
        .ok()
        .map(|i| &snapshot.drops[i])
        .ok_or_else(|| Refusal {
            object: drop_id,
            ..Refusal::of(RefuseRule::TargetGone)
        })?;
    let loc = snapshot.location_of(drop_id);
    let dim = st.route.cur_dim.as_str();
    let aboard = st.aboard(player);
    let player_loc = match aboard {
        Some(a) => DropLocation::in_space(dim, a.space),
        None => DropLocation::with_frame(dim, None, mw_mod_drops::DEFAULT_FRAME),
    };
    if !loc.same_space(&player_loc) {
        bail!("drop in different space");
    }
    let mut pile = stack_of(view, &st.catalog.items, st.players.registry())
        .ok_or_else(|| anyhow!("drop item unknown"))?;
    let outer_feet = st
        .player_feet(player)
        .or_else(|| st.players.state.core(player.0).map(|c| c.pose.pos))
        .ok_or_else(|| anyhow!("player missing"))?;
    let local_feet = aboard.map_or(outer_feet, |a| a.feet.map(f64::from));
    let outer_mm = outer_pos_mm(&st.decks, dim, &loc, pile.pos, st.world.now_ms())
        .ok_or_else(|| anyhow!("drop space missing"))?;
    let auth_cell = outer_mm.map(|v| v.div_euclid(1000));
    if let Some(space_id) = loc.space {
        let eye = [local_feet[0], local_feet[1] + 1.62, local_feet[2]];
        if space_occluded(
            &st.decks,
            &st.catalog.block_table,
            space_id,
            eye,
            pile.pos,
            st.world.now_ms(),
        ) {
            bail!("drop occluded");
        }
        // `mw_actions::base` 按局部位置核对距离：舱内掉落用舱内坐标对齐到玩家脚底坐标系。
        for i in 0..3 {
            pile.pos[i] += outer_feet[i] - local_feet[i];
        }
    }
    Ok((DropsSnap::new(Some(pile), rev), auth_cell, local_feet))
}
