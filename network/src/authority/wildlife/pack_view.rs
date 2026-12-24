//! 自定义玩法包经 `PackWorld` 看到的生物台账。

use super::{ActorOp, Wildlife};
use mw_mod_actors::ActorsRead;
use mw_packs::server::PackActor;
use mw_runtime::{ActorPose, ActorRecord};
use mw_world::ChunkPos;

impl Wildlife {
    fn pack_record(&self, rec: &ActorRecord) -> Option<PackActor> {
        Some(PackActor {
            id: rec.id,
            kind: self.actors.names().name(rec.kind)?.to_owned(),
            pose: rec.pose,
        })
    }

    pub(in crate::authority) fn pack_actor(&self, id: u64) -> Option<PackActor> {
        self.pack_record(self.actors.book().get(id)?)
    }

    pub(in crate::authority) fn pack_actors_in(&self, chunk: ChunkPos) -> Vec<PackActor> {
        let found = self.actors.book().in_chunk(super::runtime_chunk(chunk));
        found.iter().filter_map(|r| self.pack_record(r)).collect()
    }

    /// 身高（毫米），核对视线用。
    pub(in crate::authority) fn actor_height_mm(&self, id: u64) -> i32 {
        let kind = self.actors.book().get(id).map(|r| r.kind);
        let spec = kind.and_then(|k| self.actors.specs().get(&k));
        spec.map_or(0, |s| s.height_mm)
    }

    pub(in crate::authority) fn pack_set_pose(&mut self, id: u64, pose: ActorPose) {
        self.run_actor_op(ActorOp::SetPose { id, pose });
    }
}
