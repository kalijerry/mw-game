//! 单机附着空间掉落物模拟距离判定，与权威服共用 `mw_space_walk::placed_intersects_sim_range`。

use super::SpaceHost;
use mw_mod_drops::DropEnv;
use mw_motion::Time;
use mw_space::{Grid, Placed};
use mw_space_store::SpaceKey;
use mw_space_walk::{placed_intersects_sim_range, ring_drop_gravity, ring_shape_of};
use mw_world::sim_range::SimRange;

impl SpaceHost {
    /// 为附着空间构造真实物理参考系样本（大环取解析 `Drive` 导数，载具取实际物理步状态）。
    ///
    /// 严禁使用渲染插值姿态 `shown`。
    pub(super) fn drop_env(&self, key: SpaceKey, step_ms: u64) -> Option<DropEnv> {
        let space = self.spaces.get(key)?;
        if let Some(ring) = self.rings.get(&key) {
            let now = Time::from_ms(i64::try_from(step_ms).unwrap_or(i64::MAX));
            let (own, vac) = (self.owners.contains_key(&key), self.vacuum.contains(&key));
            let g = ring_drop_gravity(own, vac, self.dim_gravity().magnitude());
            let outer = if !own && !vac {
                self.dim_gravity_accel()
            } else {
                g.outer
            };
            let (placed, sample) = ring.frame_sample_for(ring_shape_of(space), now, outer)?;
            let env = DropEnv::vacuum(sample).with_grid(placed.grid);
            return Some(env.with_deck_pull(g.deck_pull));
        }
        let sample = self.yard.as_ref()?.fleet.frame_sample(key)?;
        Some(DropEnv::vacuum(sample))
    }

    /// 判断附着空间在 `step_ms` 时刻是否应推进掉落物物理（玩家乘载或外层几何与模拟范围相交）。
    pub(in crate::spaces) fn drop_space_active(
        &self,
        key: SpaceKey,
        step_ms: u64,
        riding: Option<SpaceKey>,
        sim: &SimRange,
    ) -> bool {
        if riding == Some(key) {
            return true;
        }
        let Some(space) = self.spaces.get(key) else {
            return false;
        };
        let (placed, bounds) = if let Some(ring) = self.rings.get(&key) {
            let now = Time::from_ms(i64::try_from(step_ms).unwrap_or(i64::MAX));
            let Some(placed) = ring.placed_for(ring_shape_of(space), now) else {
                return false;
            };
            (placed, None)
        } else {
            let Some(fleet) = self.yard.as_ref().map(|y| &y.fleet) else {
                return false;
            };
            let Some(pose) = fleet.pose(key) else {
                return false;
            };
            (
                Placed {
                    grid: Grid::Straight,
                    pose,
                },
                fleet.bounds(key),
            )
        };
        placed_intersects_sim_range(placed, bounds, sim)
    }
}
