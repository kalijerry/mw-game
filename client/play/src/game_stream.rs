//! 区块流与贴图槽位的只读查询，供界面、诊断和测试使用。

use crate::game::VoxelGame;
use glam::{DVec3, Vec3};
use mw_player::cell_at;
use mw_player::{Camera, Look};
use mw_scene::voxel::world_mesh::block_slots;
use mw_stream::StreamUpdate;
use mw_world::{BlockPos, BlockRegistry, Coord, CHUNK_SIZE};

impl VoxelGame {
    /// 玩家原地不动、镜头看向别处时（指挥视角），让 `at` 附近也加载出来；`None` 撤销。
    pub fn watch_at(&mut self, at: Option<DVec3>) {
        let block = |p: DVec3| {
            BlockPos::new(
                p.x.floor() as Coord,
                p.y.floor() as Coord,
                p.z.floor() as Coord,
            )
        };
        self.dim.streamer.set_watch(at.map(block));
    }

    /// 玩家周围的真方块已经画到多远（水平，格），远景从这里接手。
    ///
    /// 只要求地表常见的几层（海面所在区块和上面两层）画好；更高的山和更深的洞不算。
    pub fn drawn_reach(&self) -> f32 {
        let sea = (crate::FarTerrain::SEA as i32).div_euclid(CHUNK_SIZE);
        let at = self.player.body.pos;
        self.dim.streamer.drawn_reach([at.x, at.z], sea..=sea + 2)
    }

    /// 推进区块流一步：以镜头所在为中心加载，镜头朝向的一侧先算光照。
    pub(crate) fn stream_around(&mut self, camera: &Camera) -> StreamUpdate {
        let look = Look {
            yaw: camera.yaw,
            pitch: 0.,
        }
        .direction();
        let eye = cell_at(camera.eye);
        self.dim.streamer.set_facing([look.x, look.z]);
        let vel = self.player.body.vel;
        self.dim.streamer.set_motion(vel.to_array());
        let out = self.dim.streamer.update(BlockPos::new(eye.x, eye.y, eye.z));
        let horizon = self.meshed_ahead(vel);
        self.player.cruise.set_horizon(horizon);
        out
    }

    /// 飞行方向上画面已经准备好的距离：到第一个还没出网格的区块。`None` 表示没有限制
    /// （没在快飞，或整个视距内都好了）。自适应飞行按它限速，不飞进还没画出来的地方。
    fn meshed_ahead(&self, vel: Vec3) -> Option<f32> {
        /// 低于这个速度不用查。
        const FROM: f32 = 30.0;
        const STEP: f32 = 8.0;
        if !self.player.body.flying || vel.length() < FROM {
            return None;
        }
        let dir = vel.normalize();
        let flat = dir.x.hypot(dir.z);
        let size = CHUNK_SIZE as f32;
        let (radius_h, radius_v) = self.dim.streamer.view_radii();
        // 视距本身就是尽头，只查到最后一个该加载的区块。
        let h = (radius_h - 1).max(1) as f32 * size / flat.max(1e-3);
        let v = (radius_v - 1).max(1) as f32 * size / dir.y.abs().max(1e-3);
        let far = h.min(v);
        let at = self.player.body.pos;
        let mut seen = 0.0;
        while seen < far {
            let p = (at + (dir * (seen + STEP)).as_dvec3()).floor().as_i64vec3();
            let chunk = BlockPos::new(p.x, p.y, p.z).chunk();
            if !self.dim.streamer.is_chunk_meshed(chunk) {
                return Some(seen);
            }
            seen += STEP;
        }
        None
    }

    /// 区块流是否已空闲（目标范围内无在途生成、插入、光照或网格任务）。
    pub fn stream_is_idle(&self) -> bool {
        self.dim.streamer.is_idle()
    }

    /// 区块流累计耗时、队列峰值与等待耗时聚合。
    pub fn stream_timings(&self) -> mw_stream::StreamTimings {
        self.dim.streamer.timings()
    }

    /// 区块是否已加载进内存世界。
    pub fn is_chunk_loaded(&self, pos: mw_world::ChunkPos) -> bool {
        self.dim.streamer.is_chunk_loaded(pos)
    }

    /// 区块是否已完成至少一次当前代次的网格化（含全空区块）。
    pub fn is_chunk_meshed(&self, pos: mw_world::ChunkPos) -> bool {
        self.dim.streamer.is_chunk_meshed(pos)
    }

    /// 以当前玩家眼位为中心的视距目标区块集合。
    pub fn target_chunks(&self) -> Vec<mw_world::ChunkPos> {
        let eye = self.player.camera().eye;
        self.dim.streamer.target_chunks(BlockPos::new(
            eye.x.floor() as Coord,
            eye.y.floor() as Coord,
            eye.z.floor() as Coord,
        ))
    }

    /// 区块请求到加载、请求到首次网格完成的等待耗时样本（微秒）。
    pub fn stream_wait_samples(&self) -> (&[u64], &[u64]) {
        self.dim.streamer.wait_samples()
    }

    /// 开关流式加载侧的区块阶段诊断追踪（默认关闭）。
    pub fn set_chunk_diag_enabled(&mut self, on: bool) {
        self.dim.streamer.set_diag_enabled(on);
    }

    /// 查询流式加载侧是否已开启区块阶段诊断追踪。
    pub fn chunk_diag_enabled(&self) -> bool {
        self.dim.streamer.diag_enabled()
    }

    /// 渲染器完成网格上传后通知流式加载将对应区块推进到 `Shown`。
    pub fn mark_chunks_uploaded(&mut self, keys: &[[Coord; 3]]) {
        self.dim.streamer.mark_uploaded(keys);
    }

    /// 取走自上次以来流式加载累积的区块诊断阶段变化事件。
    pub fn drain_chunk_diag_events(&mut self) -> Vec<mw_stream::StreamDiagEvent> {
        self.dim.streamer.drain_diag_events()
    }

    /// 可见方块和各面的驻留槽位，交给材质包生成纹理数组。
    pub fn tile_blocks(&self) -> Vec<(String, [u16; 6])> {
        self.slots.blocks(&block_slots(&*self.registry))
    }

    /// 模型盒子的一张贴图驻留在哪个槽位。
    pub fn tile_slot(&self, texture: u32) -> u16 {
        self.slots.slot(texture)
    }

    /// 看得穿的液体用的贴图槽位。
    pub fn liquid_tiles(&self) -> Vec<u16> {
        let kinds = (0..=u8::MAX).map_while(|k| self.registry.fluid_kind(k));
        kinds
            .filter(|k| k.translucent)
            .map(|k| self.slots.slot(k.texture))
            .collect()
    }

    /// 模型盒子面用到的贴图：驻留槽位和资源包里的贴图名。
    pub fn tile_names(&self) -> Vec<(u16, String)> {
        let slot = |id| self.slots.slot(id);
        crate::tile_use::textures(&self.registry, &self.models)
            .into_iter()
            .map(|(id, n)| (slot(id), n.to_string()))
            .collect()
    }
}
