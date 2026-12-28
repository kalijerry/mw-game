//! 下工程命令前对人的核对：够不够得着、是不是创造模式、工程仓归不归他用。

use crate::authority::state::AuthorityState;
use anyhow::{anyhow, bail, Result};
use mw_actions::reach::block_reach;
use mw_command::POST_BLOCK;
use mw_coord::Coord;
use mw_crew::{nearest_depot, BUILDER_ITEM, DEPOT_BLOCK};
use mw_mod_containers::supply_stock;
use mw_mod_player::Mode;
use mw_session::PlayerId;

/// 触达余量：位姿有一刻的滞后，指挥台按格子中心量。
const REACH_SLACK: f32 = 2.0;

/// `post` 附近归他用的工程仓；`from` 是提示里称呼 `post` 的名字。
pub(super) fn own_depot(
    st: &AuthorityState,
    player: PlayerId,
    post: [Coord; 3],
    from: &str,
) -> Result<[Coord; 3]> {
    let block = st.catalog.block_table.id(DEPOT_BLOCK);
    let depot = nearest_depot(post, |p| block.is_some() && st.block_at(p) == block)
        .ok_or_else(|| anyhow!("{from} 8 格内没有工程仓"))?;
    if !st.may_use_depot(player, depot) {
        bail!("你不能使用这个工程仓");
    }
    Ok(depot)
}

/// 整座照图搭要工程仓里有施工机器人；没有时工程单位只能挖和填。
pub(super) fn has_builder(st: &AuthorityState, depot: [Coord; 3]) -> Result<()> {
    let held = supply_stock(&st.chests.containers, &[depot]);
    if held.get(BUILDER_ITEM).copied().unwrap_or(0) == 0 {
        bail!("整座搭建要工程仓里放着施工机器人，没有时工程单位只能挖和填");
    }
    Ok(())
}

pub(super) fn creative(st: &AuthorityState, player: PlayerId) -> bool {
    let core = st.players.core(player);
    core.is_some_and(|c| c.mode == Mode::Creative)
}

/// 人要站在指挥台前，台子也确实在那里。
pub(super) fn at_post(st: &AuthorityState, player: PlayerId, post: [Coord; 3]) -> Result<()> {
    near(st, player, post)?;
    let block = st.catalog.block_table.id(POST_BLOCK);
    if block.is_none() || st.block_at(post) != block {
        bail!("这里没有指挥台");
    }
    Ok(())
}

/// 人够得着这一格。
pub(super) fn near(st: &AuthorityState, player: PlayerId, post: [Coord; 3]) -> Result<()> {
    let feet = st
        .player_feet(player)
        .ok_or_else(|| anyhow!("还没进入世界"))?;
    let gap: f64 = (0..3)
        .map(|k| (post[k] as f64 + 0.5 - feet[k]).powi(2))
        .sum();
    if gap.sqrt() > f64::from(block_reach() + REACH_SLACK) {
        bail!("离得太远");
    }
    Ok(())
}
