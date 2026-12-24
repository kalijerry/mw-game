//! 底座生物台账在 [`VoxelGame`] 上的对外只读与测试辅助接口。

use crate::game::VoxelGame;
use mw_runtime::{ActorRecord, NameTable, Residency};
use mw_scene::voxel::actors::{raycast_actors, ActorHit, ActorRenderInstance};
use mw_world::Coord;

impl VoxelGame {
    /// 按已登记的种类名称生成生物；未登记该种类时返回 `None`。
    pub fn spawn_actor_kind(
        &mut self,
        kind: &str,
        pos_mm: [Coord; 3],
        residency: Option<Residency>,
    ) -> Option<u64> {
        if self.remote_life.is_some() {
            return None;
        }
        self.dim.actors.spawn_kind(kind, pos_mm, residency)
    }

    /// 取回用于渲染与拾取的插值生物实例列表。
    pub fn actor_instances(&self, alpha: f32) -> Vec<ActorRenderInstance> {
        if let Some(state) = &self.remote_life {
            let mut all = state.instances(alpha);
            self.stand_on_decks(&mut all);
            self.place_ridden_boat(&mut all);
            return all;
        }
        let mut all = self.dim.actors.instances(alpha);
        self.stand_on_decks(&mut all);
        all
    }

    /// 对当前活跃生物执行 AABB 射线命中检测。
    pub fn hit_actor<P: Into<f64>>(
        &self,
        eye: [P; 3],
        dir: [f32; 3],
        reach: f32,
    ) -> Option<ActorHit> {
        let mut instances = self.actor_instances(1.0);
        // 坐着的那条船不挡自己的准星。
        instances.retain(|a| Some(a.id) != self.riding());
        raycast_actors(eye.map(Into::into), dir, reach, &instances)
    }

    /// 查询活跃生物记录。
    pub fn actor_record(&self, id: u64) -> Option<ActorRecord> {
        if let Some(state) = &self.remote_life {
            return state.records.get(&id).copied();
        }
        self.dim.actors.record(id)
    }

    /// 活跃生物总数。
    pub fn active_actor_count(&self) -> usize {
        if let Some(state) = &self.remote_life {
            return state.records.len();
        }
        self.dim.actors.active_len()
    }

    /// 返回当前 `"actor"` 种类名称表。
    pub fn actor_kind_table(&self) -> &NameTable {
        self.dim.actors.kind_table()
    }
}
