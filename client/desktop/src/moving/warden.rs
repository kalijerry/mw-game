//! 把两种守卫从通用生物里挑出来，按它们自己的动作推断和造型画。

use mw_play::VoxelGame;
use mw_scene::voxel::actor_anim::ActorAnim;
use mw_scene::voxel::actors::ActorRenderInstance;
use mw_scene::voxel::sentinel::{sentinel_mesh, SentinelTracker};
use mw_scene::voxel::warden::{warden_mesh, WardenTracker};
use mw_scene::voxel::{actor_mesh, ChunkMesh};

/// 守卫的动作记忆和去掉守卫后的名单缓冲。
#[derive(Default)]
pub struct Warden {
    tracker: WardenTracker,
    sentinels: SentinelTracker,
    others: Vec<usize>,
}

impl Warden {
    /// 返回 `kept` 里不是守卫的下标，和守卫们的网格。
    /// 守卫不按视野裁剪：它比碰撞箱大得多，看不见时动作也要接着推。
    #[allow(clippy::too_many_arguments)]
    pub fn show(
        &mut self,
        game: &VoxelGame,
        actors: &[ActorRenderInstance],
        kept: &[usize],
        anims: &[ActorAnim],
        dt: f32,
        eye: [f64; 3],
        revision: u64,
    ) -> (&[usize], Vec<ChunkMesh>) {
        self.others.clear();
        self.others.extend(
            kept.iter().copied().filter(|&i| {
                !VoxelGame::is_warden(&actors[i]) && !VoxelGame::is_sentinel(&actors[i])
            }),
        );
        let sights: Vec<_> = actors
            .iter()
            .zip(anims)
            .filter(|(a, _)| VoxelGame::is_warden(a))
            .map(|(a, anim)| game.warden_sight(a, anim.yaw.unwrap_or(a.yaw)))
            .collect();
        let mut meshes = Vec::new();
        if let Some(tiles) = game.warden_tiles() {
            let shield = game.mainline_hud().boss_shielded();
            for draw in self.tracker.update(dt, &sights, shield, eye, tiles) {
                meshes = actor_mesh::merge_dynamic(meshes, vec![warden_mesh(&draw, revision)]);
            }
        }
        let sights: Vec<_> = actors
            .iter()
            .zip(anims)
            .filter(|(a, _)| VoxelGame::is_sentinel(a))
            .map(|(a, anim)| game.sentinel_sight(a, anim.yaw.unwrap_or(a.yaw)))
            .collect();
        if let Some(tiles) = game.sentinel_tiles() {
            for draw in self.sentinels.update(dt, &sights, eye, tiles) {
                meshes = actor_mesh::merge_dynamic(meshes, vec![sentinel_mesh(&draw, revision)]);
            }
        }
        (&self.others, meshes)
    }
}
