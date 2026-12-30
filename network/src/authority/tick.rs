//! 权威世界的一拍：各维度走统一的 [`step_dimension`] 管线，宿主级跨维度步骤从主维度跑一次。
//!
//! 差异核查结论（原主维度 `tick.rs` vs 原额外维度 `dim_route.rs::tick_extra`）：
//! - **补齐统一（维度独有）**：`step_space_fall`（附着空间下落刚体模拟，原额外维度遗漏）；
//!   `step_farm`、`step_husbandry`、`step_combat`、`step_mainline`、`step_packs`、`step_factory`、
//!   `step_hoppers` 顺序统一收口至 [`step_dimension`]（农耕/畜牧/战斗 -> 主线 -> 玩法包 -> 工厂 -> 漏斗）。
//! - **设计保留主维度（或内部按维度门控）**：`step_hamlets`（自然小村只在主维度触发，内部已判
//!   `cur_dim == main()`）；`mainline::step_mainline`（仅主维度推进全局时钟 `world_ms`）。
//! - **宿主全局（跨维度单次）**：`step_forces`（全局玩家受力队列）、`step_armor_enchants`（遍历
//!   在线玩家并通过 `in_dim` 分发）、`tick_life`（全局体征/饮食/钓鱼/敌怪命中）、`step_campfires`
//!   （全局篝火列表按 `in_dim` 分发）、`step_freight`（跨维度货运回主维度箱子）、`step_supply`（库网间的物料胶囊）、`step_web`、
//!   `beat_journal`。

use super::dim_route::{refresh_extra, tick_extra};
use super::state::{refresh_publications, AuthorityState};
use anyhow::Result;

/// 推进当前换入维度的全部维度独有模拟步骤（主维度与额外维度共用同一顺序）。
pub(super) fn step_dimension(st: &mut AuthorityState) -> Result<()> {
    st.tick_load_tickets();
    st.step_world()
        .map(|_| st.reconcile_residency())
        .and_then(|_| st.step_warp_pearls())
        .and_then(|_| st.step_wildlife())
        .and_then(|_| st.step_base_ecology())
        .and_then(|_| st.step_nature())
        .and_then(|_| st.step_fleet())
        .and_then(|_| st.step_guns())
        .and_then(|_| st.step_enemy_ships())
        .and_then(|_| st.step_wreck_salvage())
        .and_then(|_| st.step_space_fall())
        .and_then(|_| st.step_passengers())
        .and_then(|_| st.step_hamlets())
        .and_then(|_| st.step_circuit())
        .and_then(|_| st.step_farm())
        .and_then(|_| st.step_husbandry())
        .and_then(|_| st.step_combat())
        .and_then(|_| super::mainline::step_mainline(st))
        .and_then(|_| st.step_packs())
        .and_then(|_| st.step_factory())
        .and_then(|_| st.step_hoppers())
        .and_then(|_| st.step_copper_golems())
        .and_then(|_| st.step_emitters())
        .and_then(|_| st.step_jukeboxes())
}

pub(super) fn tick(st: &mut AuthorityState) -> Result<()> {
    st.expire_players();
    // `/tick` 停住时只把改动发出去，世界不走。
    if !st.server.srv_world.hold.advance() {
        st.tick_load_tickets();
        return st
            .step_web()
            .and_then(|_| st.beat_journal())
            .and_then(|_| refresh_publications(st).map(|_| ()));
    }
    step_dimension(st)
        .and_then(|()| tick_extra(st))
        .and_then(|()| st.step_forces())
        .and_then(|()| st.step_armor_enchants())
        .and_then(|()| st.tick_life())
        .and_then(|()| st.step_brewing())
        .and_then(|()| st.step_cauldrons())
        .and_then(|()| st.step_campfires())
        .and_then(|()| st.step_furnaces())
        .and_then(|()| st.step_freight())
        .and_then(|()| st.step_supply())
        .and_then(|()| super::quest::step(st))
        .and_then(|()| st.step_web())
        .and_then(|()| st.beat_journal())
        .and_then(|()| refresh_publications(st).map(|_| ()))
        .and_then(|()| refresh_extra(st))
}

#[cfg(test)]
mod tests;
