//! 从 `drops` 拆出：`evacuate_space_drops`、`evacuate_gone_drops`、`evacuate_missing_drops` 等。

use super::*;

impl VoxelGame {
    /// 把已消失空间名下的全部掉落物转回外层世界，一件不少。
    pub(in crate::spaces) fn evacuate_space_drops(&mut self, key: SpaceKey, pose: Option<Pose>) {
        if self.dim.simulation.revision(DROPS_ID).is_none() {
            return;
        }
        let loc = DropLocation::in_space(DEFAULT_DIM, key.0);
        let drops = self.dim.simulation.state().base.loose.all();
        let moving: Vec<_> = drops
            .iter()
            .filter(|d| drops.is_in(d.id, &loc))
            .map(|d| {
                let (pos, vel) = match pose {
                    Some(p) => release_drop_to_outer(d.pos, d.vel, p),
                    None => (d.pos, d.vel),
                };
                (d.id, pos, vel)
            })
            .collect();
        if moving.is_empty() {
            return;
        }
        if let Some(state) = self.dim.simulation.edit(DROPS_ID) {
            let sys = state.base.loose.drops_mut();
            let overworld = DropLocation::overworld();
            for (id, pos, vel) in moving {
                sys.transfer_to(id, overworld.clone(), pos, vel);
            }
        }
    }

    /// 批量迁出一组已消失空间的掉落物，优先使用消失前记录的姿态。
    pub(in crate::spaces) fn evacuate_gone_drops(
        &mut self,
        gone: &[SpaceKey],
        pre_poses: &[(SpaceKey, Pose)],
    ) {
        for &key in gone {
            let pose = pre_poses
                .iter()
                .find_map(|(k, p)| (*k == key).then_some(*p));
            self.evacuate_space_drops(key, pose);
        }
    }

    /// 迁出 `pre_poses` 中所有已从 `self.dim.spaces.spaces` 移除的空间名下的掉落物。
    pub(in crate::spaces) fn evacuate_missing_drops(&mut self, pre_poses: &[(SpaceKey, Pose)]) {
        let gone: Vec<_> = pre_poses
            .iter()
            .filter(|(k, _)| self.dim.spaces.spaces.get(*k).is_none())
            .map(|(k, _)| *k)
            .collect();
        self.evacuate_gone_drops(&gone, pre_poses);
    }

    /// 把已经离开指定载具包围盒的掉落物按连续位置与速度转回外层世界。
    pub(super) fn release_exited_vehicle_drops(&mut self, key: SpaceKey) {
        if self.dim.spaces.rings.contains_key(&key) {
            return;
        }
        let Some((pose, bounds)) = self
            .dim
            .spaces
            .yard
            .as_ref()
            .and_then(|y| Some((y.fleet.pose(key)?, y.fleet.bounds(key)?)))
        else {
            return;
        };
        let loc = DropLocation::in_space(DEFAULT_DIM, key.0);
        let drops = self.dim.simulation.state().base.loose.all();
        let exited: Vec<_> = drops
            .iter()
            .filter(|d| drops.is_in(d.id, &loc) && outside_vehicle_bounds(d.pos, bounds))
            .map(|d| {
                let (pos, vel) = release_drop_to_outer(d.pos, d.vel, pose);
                (d.id, pos, vel)
            })
            .collect();
        if exited.is_empty() {
            return;
        }
        if let Some(state) = self.dim.simulation.edit(DROPS_ID) {
            let sys = state.base.loose.drops_mut();
            let overworld = DropLocation::overworld();
            for (id, pos, vel) in exited {
                sys.transfer_to(id, overworld.clone(), pos, vel);
            }
        }
    }
}
