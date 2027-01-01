//! 桌面后端只借用已提取的资源。实际上传、剔除和设备状态都由后端核对。
use super::WgpuHost;
use glam::DVec3;
use mw_play::VoxelGame;
use mw_scene::{
    delivery::{materials::TileSet, Batch, Capabilities, Coverage},
    voxel::Frustum,
};

/// 可带到加载线程的纯 CPU 步骤。设备留在窗口线程，字节上限取自当前宿主。
pub(crate) struct TilePreparation {
    pub limit: usize,
    pub encode: fn(&TileSet) -> Result<Vec<u32>, String>,
}

pub(crate) struct PreparedTiles {
    pub tiles: TileSet,
    pub encoded: Vec<u32>,
    pub log: Vec<String>,
}

impl TilePreparation {
    pub fn read(
        &self,
        blocks: &[(String, [u16; 6])],
        names: &[(u16, String)],
    ) -> Result<PreparedTiles, String> {
        let mut size = crate::voxel_pack::chosen_size();
        let mut log = Vec::new();
        loop {
            let (tiles, notes) = crate::voxel_pack::tiles_at(size, blocks, names);
            let encoded = (self.encode)(&tiles)?;
            let bytes = encoded.len() * 4;
            if bytes <= self.limit {
                log.extend(notes);
                return Ok(PreparedTiles {
                    tiles,
                    encoded,
                    log,
                });
            }
            let next = tiles.size / 2;
            if next < 16 || size.is_some_and(|n| n <= next) {
                return Err(format!(
                    "最低材质精度需要 {bytes} 字节，设备仅支持 {} 字节",
                    self.limit
                ));
            }
            log.push(format!("材质数据超出设备单缓冲限制，调整为 {next} 像素"));
            size = Some(next);
        }
    }
}

pub(crate) trait SceneSink {
    /// 既有后端可在移交网格前填充自己的补充输入。
    fn prepare_aux(&mut self, _game: &VoxelGame, _out: &mw_play::FrameOutput) {}
    fn bench_sky(&mut self, _env: &mw_world::environment::EnvironmentView) {}
    fn apply_resources(&mut self, eye: DVec3, batch: &Batch) -> bool;
    fn sight(&mut self) -> f32 {
        0.0
    }
    fn origin(&mut self, _eye: DVec3) -> [i64; 2] {
        [0; 2]
    }
    fn world_tiles(&self) -> Option<(u64, &TileSet)> {
        None
    }
    fn wants_world_tiles(&self, _source: u64) -> bool {
        false
    }
    fn tile_preparation(&self) -> TilePreparation {
        TilePreparation {
            limit: usize::MAX,
            encode: |_| Ok(Vec::new()),
        }
    }
    fn install_tiles(
        &mut self,
        source: u64,
        tiles: TileSet,
        _encoded: Vec<u32>,
    ) -> Result<(), String> {
        self.set_world_tiles(source, tiles)
    }
    fn set_world_tiles(&mut self, _source: u64, _tiles: TileSet) -> Result<(), String> {
        Ok(())
    }
    fn scene_capabilities(&self) -> Capabilities {
        Capabilities::default()
    }
    fn coverage(&mut self, _keys: &[[i64; 3]], _frustum: &Frustum) -> Option<Coverage> {
        None
    }
    fn uploaded(&mut self, _key: [i64; 3]) -> bool {
        false
    }

    fn open_bench(
        &mut self,
        game: &VoxelGame,
        _tier: mw_graphics::voxel::pack::Tier,
    ) -> Result<(), String> {
        let blocks = game.tile_blocks();
        let names = game.tile_names();
        let source = crate::voxel_view::source(&blocks, &names);
        let made = self.tile_preparation().read(&blocks, &names)?;
        for line in made.log {
            eprintln!("{line}");
        }
        self.install_tiles(source, made.tiles, made.encoded)
    }
}

impl SceneSink for WgpuHost {
    fn prepare_aux(&mut self, game: &VoxelGame, out: &mw_play::FrameOutput) {
        self.0.follow(out.camera.eye);
        crate::probe::timed("upload.grid", || {
            crate::voxel_grid::update(&mut self.0, game, out)
        });
    }
    fn bench_sky(&mut self, env: &mw_world::environment::EnvironmentView) {
        crate::voxel_view::set_environment(&mut self.0, env);
    }
    fn apply_resources(&mut self, eye: DVec3, batch: &Batch) -> bool {
        crate::voxel_view::apply(&mut self.0, eye, &batch.changes, batch.full)
    }
    fn sight(&mut self) -> f32 {
        self.0.voxels().map_or(0., |(v, _)| v.fog[1])
    }
    fn origin(&mut self, eye: DVec3) -> [i64; 2] {
        self.0.follow(eye);
        self.0.voxels().map_or([0; 2], |(v, _)| v.origin().blocks())
    }
    fn world_tiles(&self) -> Option<(u64, &TileSet)> {
        self.3.as_ref().map(|(key, tiles)| (*key, tiles))
    }
    fn set_world_tiles(&mut self, source: u64, tiles: TileSet) -> Result<(), String> {
        // 图形线程已经用这份输入建好管线。只接管 CPU 数据供后续恢复和采集。
        self.3 = Some((source, tiles));
        Ok(())
    }
    fn scene_capabilities(&self) -> Capabilities {
        Capabilities {
            materials: true,
            spaces: true,
            visibility_receipt: true,
        }
    }
    fn coverage(&mut self, keys: &[[i64; 3]], frustum: &Frustum) -> Option<Coverage> {
        let (v, _) = self.0.voxels()?;
        Some(Coverage {
            resident: v.uploaded_chunk_count(),
            all_uploaded: keys.iter().all(|&k| v.has_uploaded_chunk(k)),
            all_drawn_or_culled: v.all_drawn_or_culled(keys, frustum),
        })
    }
    fn uploaded(&mut self, key: [i64; 3]) -> bool {
        self.0
            .voxels()
            .is_some_and(|(v, _)| v.has_uploaded_chunk(key))
    }
    fn open_bench(
        &mut self,
        game: &VoxelGame,
        tier: mw_graphics::voxel::pack::Tier,
    ) -> Result<(), String> {
        let mut made = crate::voxel_view::prepare(
            &self.0.voxel_builder(),
            &game.tile_blocks(),
            &game.tile_names(),
            tier,
        )?;
        let tiles = made.tiles.take();
        crate::voxel_view::install(&mut self.0, made)?;
        self.3 = tiles;
        Ok(())
    }
}

#[cfg(target_os = "macos")]
impl SceneSink for super::metal_host::MetalHost {
    fn bench_sky(&mut self, env: &mw_world::environment::EnvironmentView) {
        self.renderer
            .set_sky_override(Some(mw_scene::voxel::sky::SkyState::from_environment(env)));
    }
    fn sight(&mut self) -> f32 {
        self.fog_end
    }
    fn origin(&mut self, eye: DVec3) -> [i64; 2] {
        let origin = self.renderer.render_origin();
        origin.follow(eye).unwrap_or(origin).blocks()
    }
    fn scene_capabilities(&self) -> Capabilities {
        Capabilities {
            materials: false,
            spaces: true,
            visibility_receipt: true,
        }
    }
    fn world_tiles(&self) -> Option<(u64, &TileSet)> {
        self.tiles.as_ref().map(|(key, tiles)| (*key, tiles))
    }
    fn wants_world_tiles(&self, source: u64) -> bool {
        self.tiles.as_ref().is_none_or(|t| t.0 != source)
    }
    fn set_world_tiles(&mut self, source: u64, mut tiles: TileSet) -> Result<(), String> {
        // 保留同序的完整材质。当前原生管线只采颜色，能力回执明确报告限制。
        self.renderer.set_scene_tiles(&mut tiles)?;
        self.install_fx_textures();
        self.tiles = Some((source, tiles));
        Ok(())
    }
    fn apply_resources(&mut self, _eye: DVec3, batch: &Batch) -> bool {
        if batch.full {
            self.renderer.clear_scene_meshes();
        }
        let c = &batch.changes;
        let mut ok = true;
        crate::probe::timed("upload.chunks", || {
            for &k in &c.removed {
                self.renderer.remove_chunk_mesh(k);
            }
            for mesh in &c.meshes {
                ok &= self.renderer.upload_chunk_mesh(mesh);
            }
        });
        for &id in &c.spaces.gone {
            self.renderer.remove_space(id);
        }
        for s in &c.spaces.frames {
            for k in &s.removed {
                self.renderer.remove_space_chunk(s.id, k.map(i64::from));
            }
            if let Some(ring) = s.bend {
                self.renderer.bend_space(s.id, ring);
            }
            self.renderer.upload_space(s.id, &s.meshes);
            if s.hidden {
                self.renderer.hide_space(s.id);
            } else {
                self.renderer.place_space(s.id, s.place, s.cut);
            }
        }
        ok
    }
    fn uploaded(&mut self, key: [i64; 3]) -> bool {
        self.renderer.has_scene_mesh(key)
    }
    fn coverage(&mut self, keys: &[[i64; 3]], _frustum: &Frustum) -> Option<Coverage> {
        let resident = self.renderer.world_chunk_count();
        let all_uploaded = keys.iter().all(|&key| self.renderer.has_scene_mesh(key));
        // 当前原生实现按整个非空驻留集绘制，逐块核对已上传后，还必须核对实际发出的总数。
        Some(Coverage {
            resident,
            all_uploaded,
            all_drawn_or_culled: all_uploaded
                && self.last_stats.world_chunks_drawn as usize == resident,
        })
    }
}
