//! 服务端的钓鱼：记着每个玩家抛出去的线与浮漂状态，分发右键钩子。
//! 浮漂推进与提竿结算在 `step.rs`；规则在 `mw_sandbox::fishing`，与单机同一份。
mod loot;
mod step;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_flow;
mod used;
pub(super) use super::hand_use::post::PostUse;
pub(super) use used::Used;

use super::state::AuthorityState;
use anyhow::Result;
use loot::plan_use;
use mw_actions::base::BaseViews;
use mw_coord::Coord;
use mw_sandbox::fishing::{launch_bobber, BobberState, Line};
use mw_session::PlayerId;
use mw_wire::{BobberPayload, BobberWireState};
use mw_world::BlockPos;
use mw_worldgen::dimension::{derive_seed, DimensionId};
use std::collections::BTreeMap;

/// 一名玩家在抛的浮漂与咬钩状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::authority) struct Cast {
    pub(in crate::authority) line: Line,
    pub(in crate::authority) told: bool,
    pub(in crate::authority) water: Option<BlockPos>,
    pub(in crate::authority) bobber_mm: [Coord; 3],
    pub(in crate::authority) vel_mm_s: [i32; 3],
    pub(in crate::authority) phase: BobberState,
    pub(in crate::authority) cast_ms: u64,
    pub(in crate::authority) trail_seed: u64,
    pub(in crate::authority) open_water: bool,
    pub(in crate::authority) lure: u8,
    pub(in crate::authority) luck: u8,
}

impl Cast {
    /// 是否为仅含咬钩时刻、无世界浮漂坐标的 v1 旧档。
    pub(in crate::authority) fn is_legacy(&self) -> bool {
        self.water.is_none() && self.phase != BobberState::Flying
    }

    pub(in crate::authority) fn legacy(line: Line, told: bool) -> Self {
        Self {
            line,
            told,
            water: None,
            bobber_mm: [0; 3],
            vel_mm_s: [0; 3],
            phase: BobberState::Floating,
            cast_ms: 0,
            trail_seed: line.bite_at_ms,
            open_water: false,
            lure: 0,
            luck: 0,
        }
    }

    pub(in crate::authority) fn wire_payload(&self, owner: u64) -> BobberPayload {
        let state = match self.phase {
            BobberState::Flying => BobberWireState::Flying,
            BobberState::Floating => BobberWireState::Floating,
            BobberState::Trail => BobberWireState::Trail,
            BobberState::Biting => BobberWireState::Biting,
        };
        BobberPayload {
            owner,
            state,
            vel_mm_s: self.vel_mm_s,
            bite_at_ms: self.line.bite_at_ms,
            trail_seed: self.trail_seed,
            open_water: self.open_water,
        }
    }
}

/// 抛出的线，外加世界种子（渔获时机、战利品和遗迹宝箱内容都从它推出）。
pub(super) struct Angling {
    pub(super) seed: i64,
    /// 主世界钉的是默认地形时才有遗迹。
    ruins: bool,
    pub(super) last_step_ms: u64,
    pub(super) casts: BTreeMap<u64, Cast>,
    /// 本次右键 `Commit` 成功后才移除对应玩家的抛竿，确保校验或落盘失败不丢咬钩。
    pub(super) pending_clear_cast: Option<PlayerId>,
}

impl Angling {
    #[cfg(test)]
    pub(super) fn new(seed: i64, ruins: bool) -> Self {
        Self {
            seed,
            ruins,
            last_step_ms: 0,
            casts: BTreeMap::new(),
            pending_clear_cast: None,
        }
    }

    pub(super) fn open(
        seed: i64,
        ruins: bool,
        store: &mut dyn mw_save::StateStore,
    ) -> Result<Self> {
        let casts = super::hand_use::fishing_save::load(store)?;
        Ok(Self {
            seed,
            ruins,
            last_step_ms: 0,
            casts,
            pending_clear_cast: None,
        })
    }

    pub(super) fn save(&self, store: &mut dyn mw_save::StateStore) -> Result<()> {
        super::hand_use::fishing_save::save(&self.casts, store)
    }

    pub(super) fn dim_seed(&self, dim: &DimensionId) -> i64 {
        if *dim == DimensionId::main() {
            self.seed
        } else {
            derive_seed(self.seed, dim)
        }
    }

    pub(super) fn has_home_ruins(&self, dim: &DimensionId) -> bool {
        self.ruins && *dim == DimensionId::main()
    }

    /// 供区块发布层打包当前所有可见浮漂。
    pub(in crate::authority) fn replicated_bobbers(&self) -> Vec<(u64, [Coord; 3], BobberPayload)> {
        self.casts
            .iter()
            .filter(|(_, c)| !c.is_legacy())
            .map(|(&owner, c)| (owner, c.bobber_mm, c.wire_payload(owner)))
            .collect()
    }

    pub(super) fn reroll_wait(&mut self, player: u64, now: u64, open_rain: bool) {
        let Some(cast) = self.casts.get_mut(&player) else {
            return;
        };
        let roll = mw_worldgen::hash::hash3(self.seed, 0xF15, player as i64, now as i64, 0);
        cast.line = Line::new_with_mods(roll, now, open_rain, cast.lure);
        cast.trail_seed = roll;
        cast.phase = BobberState::Floating;
        cast.told = false;
    }

    pub(super) fn start_cast(
        &mut self,
        player: PlayerId,
        eye_mm: [Coord; 3],
        dir_milli: [i64; 3],
        now: u64,
        (lure, luck): (u8, u8),
    ) {
        let roll = mw_worldgen::hash::hash3(self.seed, 0xF15, player.0 as i64, now as i64, 1);
        let b = launch_bobber(eye_mm, dir_milli, now, roll);
        self.casts.insert(
            player.0,
            Cast {
                line: Line::new_with_mods(roll, now, false, lure),
                told: false,
                water: None,
                bobber_mm: b.pos_mm,
                vel_mm_s: b.vel_mm_s,
                phase: BobberState::Flying,
                cast_ms: now,
                trail_seed: roll,
                open_water: false,
                lure,
                luck,
            },
        );
    }

    #[cfg(test)]
    pub(super) fn cast_of(&self, player: u64) -> Option<Cast> {
        self.casts.get(&player).copied()
    }
}

/// 舀水倒水、抽屉加深件、篝火认矿、档案柜与指南针、封存宝箱、取芯和钓鱼这几种右键；其余返回 `None`。
pub(super) fn hook(
    st: &mut AuthorityState,
    views: &BaseViews<'_>,
    player: PlayerId,
    (pos, face, look): ([Coord; 3], u8, u8),
    expect_rev: u64,
) -> Result<Option<Used>> {
    st.tools.angling.pending_clear_cast = None;
    if let Some(used) = super::hand_use::wrench::plan_use(st, views, player, pos, expect_rev)? {
        return Ok(Some(used));
    }
    if let Some(p) = super::hand_use::bucket::plan_use(st, views, player, (pos, face), expect_rev)?
    {
        return Ok(Some(Used::Commit(Box::new(p))));
    }
    if let Some(used) =
        super::hand_use::spawn_egg::plan_use(st, views, player, (pos, face), expect_rev)?
    {
        return Ok(Some(used));
    }
    // 普通放置带朝向，潜行贴着砂轮搭建时不能扣掉手上的方块。
    if look == mw_world::LOOK_NONE {
        if let Some(used) =
            super::hand_use::grindstone::plan_use(st, views, player, pos, expect_rev)?
        {
            return Ok(Some(used));
        }
    }
    if let Some(used) = super::hand_use::ruin_door::plan_use(st, views, player, pos, expect_rev)? {
        return Ok(Some(used));
    }
    if let Some(used) = super::ruin_sense::plan_use(st, views, player, pos)? {
        return Ok(Some(used));
    }
    if let Some(used) = super::hand_use::realm_map::plan_use(st, views, player, pos)? {
        return Ok(Some(used));
    }
    if let Some(used) = super::hand_use::cartography::plan_use(st, views, player, pos)? {
        return Ok(Some(used));
    }
    if let Some(used) = super::hand_use::realm_relink::plan_use(st, views, player, pos)? {
        return Ok(Some(used));
    }
    if let Some(used) = super::hand_use::gate_book::plan_use(st, views, player, pos)? {
        return Ok(Some(used));
    }
    if look == mw_world::LOOK_NONE {
        if let Some(used) = super::hand_use::realm_trophy::plan_use(st, views, player, pos)? {
            return Ok(Some(used));
        }
    }
    if let Some(used) = super::factory::layout_card::plan_use(st, views, player, pos)? {
        return Ok(Some(used));
    }
    if let Some(used) = super::factory::mover::plan_use(st, views, player, (pos, face))? {
        return Ok(Some(used));
    }
    if let Some(used) = super::factory::wand::plan_use(st, views, player, pos)? {
        return Ok(Some(used));
    }
    if let Some(used) = super::hand_use::deposit_extractor::plan_use(st, views, player, pos)? {
        return Ok(Some(used));
    }
    if let Some(used) = super::hand_use::assay::plan_use(st, views, player, pos)? {
        return Ok(Some(used));
    }
    if let Some(used) = super::copper_golem::interact::plan_block_use(st, views, player, pos)? {
        return Ok(Some(used));
    }
    if let Some(used) = super::hand_use::campfire::plan_use(st, views, player, pos)? {
        return Ok(Some(used));
    }
    if let Some(used) = super::hand_use::brewing::plan_use(st, views, player, pos)? {
        return Ok(Some(used));
    }
    if let Some(used) = super::hand_use::cauldron::plan_use(st, views, player, pos)? {
        return Ok(Some(used));
    }
    if let Some(used) = super::hand_use::camping::plan_use(st, views, player, pos)? {
        return Ok(Some(used));
    }
    if let Some(used) =
        super::wildlife::ecology::plan_fence_use(st, views, player, pos, expect_rev)?
    {
        return Ok(Some(used));
    }
    if let Some(used) = super::wildlife::ecology::plan_throw(st, views, player, pos, expect_rev)? {
        return Ok(Some(used));
    }
    let creative = st.creative(player);
    if let Some((p, said)) =
        super::hand_use::drawer::plan_use(&st.catalog.block_names, views, player, creative, pos)?
    {
        if let Some(said) = said {
            st.online.chat.tell(player, said)?;
        }
        return Ok(Some(Used::Commit(Box::new(p))));
    }
    if let Some(used) = super::vault_tools::plan_use(st, views, player, pos)? {
        return Ok(Some(used));
    }
    if let Some(p) = super::treasure::plan_use(st, views, player, pos, expect_rev)? {
        return Ok(Some(Used::Commit(Box::new(p))));
    }
    if let Some(p) = super::core_sample::plan_use(st, views, player, pos, expect_rev)? {
        return Ok(Some(Used::Commit(Box::new(p))));
    }
    plan_use(st, views, player, pos)
}
