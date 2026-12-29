//! 服务端敌怪实心方块窒息推进与掉落物落地接线。

use super::ground::ServerGround;
use crate::authority::death_scatter::table_index;
use crate::authority::state::AuthorityState;
use crate::authority::wildlife::Wildlife;
use anyhow::Result;
use mw_coord::Coord;
use mw_mod_combat::host::{mob_spoils, CombatHost, SuffocationOutcome, MOB_KINDS};
use mw_runtime::action::ResKey;

/// 倒下的敌怪等待落地的战利品：`(位姿毫米, 物品键和数量)`。
pub(super) type SuffocationSpoil = ([Coord; 3], Vec<(&'static str, u32)>);

/// 按这只敌怪的种类查掉落。要在它从生物台账移除之前调用。
pub(super) fn spoils_of(wildlife: &Wildlife, id: u64, bones: u32) -> Vec<(&'static str, u32)> {
    let kind = MOB_KINDS.into_iter().find(|k| wildlife.is_kind(id, k));
    mob_spoils(kind.unwrap_or_default(), id, bones)
}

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
            SuffocationOutcome::Killed { id, pose, loot, .. } => {
                spoils.push((pose.pos_mm, spoils_of(wildlife, id, loot)));
                wildlife.kill(id);
            }
        }
    }
    spoils
}

impl AuthorityState {
    /// 将倒下的敌怪战利品作为掉落物落在原地。
    pub(super) fn land_mob_spoils(&mut self, spoils: Vec<SuffocationSpoil>) -> Result<()> {
        if !self.server.srv_world.gamerules.do_mob_loot {
            return Ok(());
        }
        for (pos_mm, items) in spoils {
            let at = pos_mm.map(|v| v.div_euclid(1_000));
            for (key, count) in items {
                let item = table_index(self, &ResKey::plain(key.to_owned()));
                if let Some(item) = item.filter(|_| count > 0) {
                    self.land_spoil(at, item, count)?;
                }
            }
        }
        Ok(())
    }
}
