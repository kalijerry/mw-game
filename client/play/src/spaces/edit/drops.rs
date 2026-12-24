//! 附着空间（大环与载具）内的掉落物物理步进：按有理 120 Hz 固定步推进，参考系样本与服务端同源。

use crate::game::VoxelGame;
use mw_mod_drops::{
    outside_vehicle_bounds, release_to_outer_vel, CellBox, DropEnv, DropLocation, Field,
    MaterialDef, MaterialId, DEFAULT_DIM, DROPS_ID,
};
use mw_motion::{Pose, Time};
use mw_space_store::{Space, SpaceKey};
use mw_world::{BlockPos, BlockRegistry, Coord};
use std::collections::BTreeSet;
mod evacuate_space_drops;

struct SpaceField<'a> {
    space: &'a Space,
    reg: &'a dyn BlockRegistry,
    physics: &'a mw_physics::PhysicsRegistry,
}

impl Field for SpaceField<'_> {
    fn solid(&self, c: [Coord; 3]) -> bool {
        let b = self.space.get(BlockPos::new(c[0], c[1], c[2]));
        self.reg.is_solid(b) && !self.reg.is_liquid(b)
    }

    fn boxes(&self, c: [Coord; 3]) -> Option<Vec<CellBox>> {
        crate::loose_ground::block_boxes(self.space, self.reg, c)
    }

    fn wet(&self, c: [Coord; 3]) -> bool {
        let b = self.space.get(BlockPos::new(c[0], c[1], c[2]));
        self.reg.is_liquid(b)
    }

    fn flow(&self, _c: [Coord; 3]) -> [f32; 2] {
        [0.0; 2]
    }

    fn material_id(&self, c: [Coord; 3]) -> MaterialId {
        let b = self.space.get(BlockPos::new(c[0], c[1], c[2]));
        crate::loose::block_material_in(self.reg, Some(b), self.physics).0
    }

    fn material(&self, c: [Coord; 3]) -> MaterialDef {
        let b = self.space.get(BlockPos::new(c[0], c[1], c[2]));
        crate::loose::block_material_in(self.reg, Some(b), self.physics).1
    }
}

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
    /// 推进指定附着空间内的掉落物（仅读取该空间的局部方块与给定的参考系环境）。
    ///
    /// 推进后若载具上的掉落物离开载具包围盒，按连续位置与速度转回外层世界。
    pub fn step_space_drops(&mut self, key: SpaceKey, env: &DropEnv, dt: f32) {
        let Some(space) = self.dim.spaces.spaces.get(key) else {
            return;
        };
        let loc = DropLocation::in_space(DEFAULT_DIM, key.0);
        let reg = self.registry.as_ref();
        let physics = self.physics.as_ref();
        let field = SpaceField {
            space,
            reg,
            physics,
        };
        if let Some(state) = self.dim.simulation.edit(DROPS_ID) {
            let items = &state.base.items;
            let limit = |item: u32| crate::dropped::max_stack_or(items, item);
            state
                .base
                .loose
                .drops_mut()
                .step_in(&loc, dt, env, &field, &limit);
        }
        self.release_exited_vehicle_drops(key);
    }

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
