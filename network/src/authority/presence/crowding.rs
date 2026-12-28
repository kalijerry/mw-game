//! 放方块不能压住别人：实心方块与别的在场玩家身体相交时整次放置被拒。
//!
//! 放的人自己不在此列：垫方块时放置命令可能先于位置上报到达，由移动核对负责脱身。

use super::super::recovery::{Refusal, RefuseRule};
use super::super::state::AuthorityState;
use anyhow::{bail, Result};
use mw_coord::Coord;
use mw_player::{Aabb, CellVec, Posture};
use mw_session::PlayerId;
use mw_world::BlockId;

/// 与客户端默认手感一致的身体半宽，格。
const RADIUS: f32 = 0.3;

impl AuthorityState {
    /// `placed` 里的实心格不能与 `placer` 以外、同维度活着的玩家相交。
    pub(in crate::authority) fn ensure_unoccupied(
        &self,
        placer: PlayerId,
        placed: &[([Coord; 3], BlockId)],
    ) -> Result<()> {
        let solid = |b| self.catalog.block_table.is_solid(b);
        let cells: Vec<_> = placed
            .iter()
            .filter(|&&(_, b)| solid(b))
            .map(|&([x, y, z], _)| CellVec::new(x, y, z))
            .collect();
        if cells.is_empty() {
            return Ok(());
        }
        let here = self.route.dims.current(placer).dim;
        for (&id, entry) in &self.presence.0 {
            if id == placer
                || !self.live(id, entry)
                || self.route.dims.current(id).dim != here
                || self.life.vitals.rec(id.0).is_some_and(|r| r.is_dead())
            {
                continue;
            }
            let pose = self.pose_now(id, entry);
            let tall = Posture::of(pose.crouching, pose.prone).height();
            let body = Aabb::from_feet(pose.feet, RADIUS, tall);
            if cells.iter().any(|&c| body.overlaps_cell(c)) {
                bail!(Refusal::of(RefuseRule::TargetOccupied));
            }
        }
        Ok(())
    }
}
