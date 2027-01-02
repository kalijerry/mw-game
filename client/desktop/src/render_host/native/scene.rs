//! 场景流与活动实例。视锥仅供游戏现有实体动画选取，区块剔除由计算程序完成。
use super::super::{stream::TilePreparation, SceneSink};
use super::{camera, materials, Native};
use glam::{DMat4, DVec3, Vec3};
use mw_scene::{
    delivery::{materials::TileSet, Batch, Capabilities, Coverage},
    scene::{fovy, Frame, DEFAULT_FAR},
    voxel::{actors::ActorRenderInstance, Frustum},
};

impl SceneSink for Native {
    fn origin(&mut self, eye: DVec3) -> [i64; 2] {
        camera::origin(eye)
    }
    fn sight(&mut self) -> f32 {
        self.fog[1]
    }
    fn world_tiles(&self) -> Option<(u64, &TileSet)> {
        self.tiles.as_ref().map(|(k, v)| (*k, v))
    }
    fn wants_world_tiles(&self, source: u64) -> bool {
        self.tiles.as_ref().is_none_or(|t| t.0 != source)
    }
    fn tile_preparation(&self) -> TilePreparation {
        TilePreparation {
            limit: self.reply.storage_limit as usize,
            encode: |tiles| materials::build(tiles, &super::cracks::textures(tiles.layers.len())),
        }
    }
    fn set_world_tiles(&mut self, source: u64, tiles: TileSet) -> Result<(), String> {
        let data = (self.tile_preparation().encode)(&tiles)?;
        self.install_tiles(source, tiles, data)
    }
    fn install_tiles(&mut self, source: u64, tiles: TileSet, data: Vec<u32>) -> Result<(), String> {
        if data.len() * 4 > self.reply.storage_limit as usize {
            return Err(format!(
                "材质需要 {} 字节，超出设备单缓冲上限 {} 字节，请调低材质精度",
                data.len() * 4,
                self.reply.storage_limit
            ));
        }
        self.pending_tiles = data;
        crate::diag::log(
            mw_telemetry::Level::Info,
            "render_host",
            &format!(
                "材质边长 {}，{} 个槽，设备所需 {} 字节",
                tiles.size,
                tiles.layers.len(),
                self.pending_tiles.len() * 4
            ),
        );
        self.draws.forget_parts(&mut self.world.geometry);
        self.tiles = Some((source, tiles));
        Ok(())
    }
    fn apply_resources(&mut self, eye: DVec3, batch: &Batch) -> bool {
        self.delivered = false;
        self.last_eye = eye;
        let start = std::time::Instant::now();
        let ok = crate::probe::timed("upload.chunks", || self.world.apply_at(eye, batch));
        self.metrics.pack += start.elapsed().as_secs_f32() * 1000.;
        if ok {
            self.drained_this_frame = true;
        }
        ok
    }
    fn scene_capabilities(&self) -> Capabilities {
        Capabilities {
            materials: true,
            spaces: true,
            visibility_receipt: true,
        }
    }
    fn uploaded(&mut self, key: [i64; 3]) -> bool {
        self.world.meshes.contains_key(&(None, key))
    }
    fn coverage(&mut self, keys: &[[i64; 3]], _: &Frustum) -> Option<Coverage> {
        let all_uploaded = keys.iter().all(|&k| self.uploaded(k));
        Some(Coverage {
            resident: self.world.resident(),
            all_uploaded,
            all_drawn_or_culled: all_uploaded && self.delivered,
        })
    }
}

impl Native {
    pub(super) fn moving(
        &mut self,
        moving: &mut crate::moving::Moving,
        game: &mut mw_play::VoxelGame,
        actors: &[ActorRenderInstance],
        frame: &Frame<'_>,
    ) {
        let [w, h] = self.eye_size();
        let aspect = w as f32 / h as f32;
        let far = if frame.far > 0. {
            frame.far
        } else {
            DEFAULT_FAR
        };
        let forward = frame.forward.normalize_or(Vec3::NEG_Z).as_dvec3();
        let projection = DMat4::perspective_rh(
            fovy(frame.fov, aspect).into(),
            aspect.into(),
            0.035,
            far.into(),
        );
        let view = DMat4::look_to_rh(
            DVec3::ZERO,
            forward,
            frame.up.normalize_or(Vec3::Y).as_dvec3(),
        );
        let frustum = Frustum::from_view_proj((projection * view).as_mat4());
        let (meshes, _, machines) = moving.step_for_host(game, actors, frame, frustum);
        self.draws.dynamic = meshes;
        if let Some((shapes, poses)) = machines {
            self.draws.poses(&mut self.world.geometry, shapes, poses);
        } else {
            self.draws.machines = Default::default();
        }
    }
}
