//! 生物的渲染插值：上一帧与当前帧位姿之间按 `alpha` 混合。

use crate::actors::{ActorsState, WANDERER_KIND};
use mw_mod_actors::ActorsRead;
use mw_runtime::ACTOR_KIND;
use mw_scene::voxel::actors::{interpolate_actors, ActorMotion, ActorRenderInstance};

impl ActorsState {
    pub(crate) fn instances(&self, alpha: f32) -> Vec<ActorRenderInstance> {
        let Some(names) = self.registry.names(ACTOR_KIND) else {
            return Vec::new();
        };
        let mut motions = Vec::with_capacity(self.dom.book().len());
        for (&id, &prev) in &self.prev_poses {
            let Some(rec) = self.dom.book().get(id) else {
                continue;
            };
            let Some(spec) = self.dom.specs().get(&rec.kind) else {
                continue;
            };
            let kind_name = names.name(rec.kind).unwrap_or(WANDERER_KIND).to_owned();
            motions.push(ActorMotion {
                id,
                kind_name,
                prev_pos_mm: prev.pos_mm,
                curr_pos_mm: rec.pose.pos_mm,
                prev_yaw_mdeg: prev.yaw_mdeg,
                curr_yaw_mdeg: rec.pose.yaw_mdeg,
                half_width_mm: spec.half_width_mm,
                height_mm: spec.height_mm,
            });
        }
        interpolate_actors(&motions, alpha)
    }
}
