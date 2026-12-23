//! 服务端敌怪实心方块窒息推进与掉落物落地接线。

use super::ground::ServerGround;
use crate::authority::death_scatter::table_index;
use crate::authority::state::AuthorityState;
use crate::authority::wildlife::Wildlife;
use anyhow::Result;
use mw_coord::Coord;
use mw_mod_combat::host::{
    CombatHost, SuffocationOutcome, BONE_ITEM, MOB_KINDS, SHOCK_POWDER_ITEM,
};
use mw_runtime::action::ResKey;

/// 窒息致死后等待落地生成掉落物的战利品条目：`(位姿毫米, 骨头数, 震荡粉数)`。
pub(super) type SuffocationSpoil = ([Coord; 3], u32, u32);

/// 对模拟范围内当前存活敌怪执行实心方块窒息判定，触发红闪、死亡动画并收集掉落。
pub(super) fn settle(
    host: &mut CombatHost,
    wildlife: &mut Wildlife,
    ground: &ServerGround<'_>,
    now: u64,
    dt: u64,
    sim: Option<&mw_world::sim_range::SimRange>,
) -> Vec<SuffocationSpoil> {
    let mobs: Vec<_> = wildlife
        .active_of_any(&MOB_KINDS)
        .into_iter()
        .filter(|(_, pose)| {
            sim.is_none_or(|range| {
                let c = pose.chunk();
                range.contains_arr([c.x, c.y, c.z])
            })
        })
        .collect();
    let mut spoils = Vec::new();
    for outcome in host.step_suffocation(now, dt, &mobs, ground) {
        match outcome {
            SuffocationOutcome::Hurt { id } => {
                wildlife.mark_hurt(id);
            }
            SuffocationOutcome::Killed {
                id,
                pose,
                loot,
                powder,
                ..
            } => {
                wildlife.kill(id);
                spoils.push((pose.pos_mm, loot, powder));
            }
        }
    }
    spoils
}

impl AuthorityState {
    /// 将本刻因窒息倒下的敌怪战利品作为掉落物落在原地。
    pub(super) fn land_suffocation_spoils(&mut self, spoils: Vec<SuffocationSpoil>) -> Result<()> {
        for (pos_mm, loot, powder) in spoils {
            let at = pos_mm.map(|v| v.div_euclid(1_000));
            for (key, count) in [(BONE_ITEM, loot), (SHOCK_POWDER_ITEM, powder)] {
                let item = table_index(self, &ResKey::plain(key.to_owned()));
                if let Some(item) = item.filter(|_| count > 0) {
                    self.land_spoil(at, item, count)?;
                }
            }
        }
        Ok(())
    }
}
