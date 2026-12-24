//! 附着空间（大环与载具）内的掉落物物理步进：按有理 120 Hz 固定步推进，参考系样本与服务端同源。

use crate::game::VoxelGame;
use mw_mod_drops::{release_to_outer_vel, DropLocation, DEFAULT_DIM, DROPS_ID};
use mw_motion::{Pose, Time};
use mw_space_store::SpaceKey;

use std::collections::BTreeSet;
mod evacuate_space_drops;

/// 把附着空间局部位置与速度连续换算到外层世界（经 `release_to_outer_vel` 只叠加一次表面速度）。
pub(in crate::spaces) fn release_drop_to_outer(
    pos: [f64; 3],
    vel: [f32; 3],
    pose: Pose,
) -> ([f64; 3], [f32; 3]) {
    let outer_pos = pose.point_out(pos);
    let vel_local_in_outer = pose.way_out(vel.map(f64::from));
    let surface_vel = pose.surface_velocity(outer_pos);
    let outer_vel = release_to_outer_vel(vel_local_in_outer, surface_vel);
    (outer_pos, outer_vel.map(|v| v as f32))
}

impl VoxelGame {
    /// 记录当前含有掉落物的附着空间姿态，供停车/撞毁/拆环前留存交接基准。
    pub(in crate::spaces) fn space_drop_poses(&self) -> Vec<(SpaceKey, Pose)> {
        if self.dim.simulation.revision(DROPS_ID).is_none() {
            return Vec::new();
        }
        let drops = self.dim.simulation.state().base.loose.all();
        let keys: BTreeSet<SpaceKey> = drops
            .iter()
            .filter_map(|d| {
                let loc = drops.location_of(d.id);
                let id = (loc.dim == DEFAULT_DIM).then_some(loc.space).flatten()?;
                let expected = DropLocation::in_space(DEFAULT_DIM, id);
                loc.same_space(&expected).then_some(SpaceKey(id))
            })
            .collect();
        if keys.is_empty() {
            return Vec::new();
        }
        let now = Time::from_ms(i64::try_from(self.dim.simulation.now_ms()).unwrap_or(i64::MAX));
        keys.into_iter()
            .filter_map(|key| {
                let pose = if let Some(ring) = self.dim.spaces.rings.get(&key) {
                    let space = self.dim.spaces.spaces.get(key)?;
                    ring.placed_for(mw_space_walk::ring_shape_of(space), now)?
                        .pose
                } else {
                    self.dim.spaces.yard.as_ref()?.fleet.pose(key)?
                };
                Some((key, pose))
            })
            .collect()
    }
}
