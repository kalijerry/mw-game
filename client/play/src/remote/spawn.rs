//! 联机出生和重连时等实际碰撞快照，期间仅推进视图流，不运行物理或编辑。

use crate::{FrameOutput, VoxelGame};
use glam::DVec3;
use mw_player::cell_at;
use mw_player::MiningEvent;
use mw_world::{BlockPos, ChunkPos};
use std::collections::BTreeSet;

/// 与 `mw_wire::MAX_REL_SPEED` 对齐的入场相对速度上限（格/秒）。
const MAX_SPAWN_SPEED: f32 = 512.0;

impl VoxelGame {
    pub(super) fn remote_collision(&self) -> BTreeSet<ChunkPos> {
        let body = self.player.body.aabb(&self.player.cfg);
        let lo = cell_at(body.min - glam::DVec3::Y);
        let hi = cell_at(body.max - glam::DVec3::splat(0.0001));
        let mut chunks = BTreeSet::new();
        for x in [lo.x, hi.x] {
            for y in [lo.y, hi.y] {
                for z in [lo.z, hi.z] {
                    chunks.insert(BlockPos::new(x, y, z).chunk());
                }
            }
        }
        chunks
    }

    /// 连接中断后冻结，旧场景不能证明下次入场的碰撞就绪。
    pub fn suspend_remote(&mut self) {
        self.fx.reset_remote_hurt();
        self.dim.spaces.build_silhouettes.clear();
        if let Some(edits) = &mut self.remote_edits {
            edits.collision = None;
            edits.forget_build_placements();
        }
    }

    /// 安装服务端脚底位置，丢弃旧场景并等待脚下、身体和跨界邻块。
    pub fn apply_remote_spawn(&mut self, feet: [f64; 3]) {
        self.apply_remote_spawn_with_vel(feet, [0.0; 3]);
    }

    /// 安装服务端脚底位置与恢复速度（格/秒），丢弃旧场景并等待碰撞区块。
    pub fn apply_remote_spawn_with_vel(&mut self, feet: [f64; 3], vel: [f32; 3]) {
        if self.remote_edits.is_none() {
            return;
        }
        self.reset_remote_life();
        self.fx.reset_remote_hurt();
        self.dim.streamer.revoke_all();
        let feet = DVec3::from_array(feet);
        self.admin.spawn = feet;
        self.player.teleport(feet);
        if vel
            .iter()
            .all(|v| v.is_finite() && v.abs() <= MAX_SPAWN_SPEED)
        {
            self.player.body.vel = glam::Vec3::from_array(vel);
        }
        let collision = self.remote_collision();
        if let Some(edits) = &mut self.remote_edits {
            edits.collision = Some(collision);
        }
    }

    /// 入场位置及全部实际碰撞区块均已安装。
    pub fn remote_ready(&self) -> bool {
        self.remote_edits
            .as_ref()
            .and_then(|e| e.collision.as_ref())
            .is_some_and(|waiting| waiting.is_empty())
    }

    pub(crate) fn frozen_remote_frame(&mut self) -> FrameOutput {
        let camera = self.player.camera();
        let update = if self
            .remote_edits
            .as_ref()
            .is_some_and(|e| e.collision.is_some())
        {
            let eye = cell_at(camera.eye);
            self.dim.streamer.update(BlockPos::new(eye.x, eye.y, eye.z))
        } else {
            mw_stream::StreamUpdate {
                removed: self.dim.streamer.take_revoked(),
                ..Default::default()
            }
        };
        // 冻结时事件留给恢复后的第一帧处理，界面先看到同一批。
        let waiting = self.dim.streamer.world().pending_events().to_vec();
        self.feed.publish(waiting);
        FrameOutput {
            camera,
            meshes: update.meshes,
            removed: update.removed,
            target: None,
            mining: MiningEvent::Idle,
            holding: String::new(),
            drops: Vec::new(),
            opened: None,
            opened_vault: None,
            notices: Vec::new(),
            chest: None,
            furnace: None,
            #[cfg(feature = "farm")]
            basket: None,
            #[cfg(feature = "factory")]
            sorter: None,
            #[cfg(feature = "factory")]
            cover: None,
            #[cfg(feature = "factory")]
            tank: None,
            #[cfg(feature = "factory")]
            label: None,
            vitals: self.vitals_view(),
            died: None,
            placed: None,
            space_mining: None,
            bench: false,
            enchant: None,
            environment: self.environment_view(),
            actors: Vec::new(),
            fx_events: Vec::new(),
        }
    }
}
