//! macOS 原生 `Metal` 渲染宿主适配器：将 [`mw_metal::Renderer`] 接入 [`RenderHost`]。
//!
//! 除基线契约外已接入方向光阴影贴图、天气过渡与云雨雪、水体反射/折射近似与水下/熔岩浸没后处理
//! （环境桥接逻辑见 `metal_host_env.rs`）；其余特效按默认 no-op 降级。

pub(super) use super::metal_host_fx::{fit_fog_range, map_gpu_info, merge_textures_delta};

use super::{
    metal_host_env as env, HostCapabilities, HostDrawTimes, HostPassTime, HostVoxelStats,
    RenderHost,
};
use glam::DVec3;
use mw_metal::{FogConfig, FrameStats, Renderer, TileSet};
use mw_net::DigMark;
use mw_play::{FrameOutput, FxEvent, VoxelGame};
use mw_scene::{
    scene::Frame,
    voxel::{actors::ActorRenderInstance, ChunkMesh},
};
use mw_telemetry::GpuInfo;
use mw_world::{BlockPos, Coord};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Instant,
};
use winit::window::Window;

/// 持有 `mw_metal::Renderer` 的原生 Metal 渲染宿主适配器。
pub(crate) struct MetalHost {
    pub(super) renderer: Renderer,
    pub(super) time_of_day: f32,
    pub(super) fog_end: f32,
    window_size: [u32; 2],
    last_stats: FrameStats,
    last_draw_times: HostDrawTimes,
    tiles_source: Option<u64>,
    pending_textures: egui::TexturesDelta,
}

impl MetalHost {
    /// 打开绑定到原生窗口的 Metal 渲染宿主。
    pub(crate) fn window(window: Arc<Window>, size: [u32; 2], vsync: bool) -> Result<Self, String> {
        let safe_size = [size[0].max(1), size[1].max(1)];
        let renderer = Renderer::window(&*window, safe_size, vsync)?;
        Ok(Self {
            renderer,
            time_of_day: 0.5,
            fog_end: 0.0,
            window_size: safe_size,
            last_stats: FrameStats::default(),
            last_draw_times: HostDrawTimes::default(),
            tiles_source: None,
            pending_textures: egui::TexturesDelta::default(),
        })
    }
}

impl RenderHost for MetalHost {
    fn backend_name(&self) -> &'static str {
        "metal"
    }

    fn resize(&mut self, size: [u32; 2]) {
        let safe_size = [size[0].max(1), size[1].max(1)];
        self.window_size = safe_size;
        self.renderer.resize(safe_size);
    }

    fn suspend_window(&mut self) {}

    fn resume_window(&mut self, _window: Arc<Window>, size: [u32; 2]) -> Result<(), String> {
        self.resize(size);
        Ok(())
    }

    fn time_of_day(&self) -> f32 {
        self.time_of_day
    }

    fn set_time_of_day(&mut self, time: f32) {
        self.time_of_day = time;
        self.renderer.set_time_of_day(time);
    }

    fn fit_fog(&mut self, radius_chunks: i32) {
        let fog = fit_fog_range(radius_chunks);
        self.fog_end = fog.end;
        self.renderer.set_fog(fog);
    }

    fn set_fog_range(&mut self, near: f32, far: f32) {
        self.fog_end = far;
        self.renderer.set_fog(FogConfig {
            start: near,
            end: far,
            enabled: true,
        });
    }

    fn follow(&mut self, _eye: DVec3) {
        // `mw_metal::Backend::draw` 每帧自动按 `frame.eye` 更新 64 位相对原点。
    }

    fn upload_chunks(&mut self, removed: &[[Coord; 3]], meshes: &[ChunkMesh]) {
        for &key in removed {
            self.renderer.remove_chunk_mesh(key);
        }
        for mesh in meshes {
            self.renderer.upload_chunk_mesh(mesh);
        }
    }

    fn voxels_ready(&self) -> bool {
        self.tiles_source.is_some()
    }

    fn wants_world_tiles(&self, source: u64) -> bool {
        self.tiles_source != Some(source)
    }

    fn set_world_tiles(
        &mut self,
        source: u64,
        size: u32,
        layers: Vec<Vec<u8>>,
    ) -> Result<(), String> {
        let tiles = TileSet::new(size, layers);
        self.renderer.set_tiles(&tiles)?;
        self.install_fx_textures();
        self.tiles_source = Some(source);
        Ok(())
    }

    fn apply_egui_textures(&mut self, delta: egui::TexturesDelta) {
        if !delta.is_empty() {
            self.pending_textures.append(delta);
        }
    }

    fn flush(&mut self) {}

    fn draw(
        &mut self,
        frame: &Frame<'_>,
        ctx: &egui::Context,
        mut full: egui::FullOutput,
        screenshot: Option<&Path>,
    ) -> Result<(), String> {
        let started = Instant::now();
        full.textures_delta = merge_textures_delta(&mut self.pending_textures, full.textures_delta);
        if let Some(path) = screenshot {
            self.renderer.request_screenshot(path.to_path_buf());
        }
        let stats = self.renderer.draw(frame, ctx, full, None)?;
        let elapsed_ms = started.elapsed().as_secs_f32() * 1000.0;
        self.last_stats = stats;
        self.last_draw_times = HostDrawTimes {
            submit: elapsed_ms,
            ..HostDrawTimes::default()
        };
        Ok(())
    }

    fn take_shots(&mut self) -> Vec<(PathBuf, Result<(), String>)> {
        self.renderer
            .take_shot_outcomes()
            .into_iter()
            .map(|out| (out.path, out.result))
            .collect()
    }

    fn gpu_info(&self) -> GpuInfo {
        map_gpu_info(self.renderer.report().to_gpu_info())
    }

    fn gpu_ms(&self) -> Option<f32> {
        self.last_stats.gpu_ms
    }

    fn gpu_passes(&self) -> Vec<HostPassTime> {
        Vec::new()
    }

    fn draw_times(&self) -> HostDrawTimes {
        self.last_draw_times
    }

    fn voxel_stats(&self) -> Option<HostVoxelStats> {
        if self.tiles_source.is_none() && self.last_stats.world_chunks_drawn == 0 {
            return None;
        }
        let drawn = self.last_stats.world_chunks_drawn as usize;
        Some(HostVoxelStats {
            visible_chunks: self.renderer.world_chunk_count(),
            drawn_chunks: drawn,
            truncated_chunks: 0,
            draw_calls: drawn,
            arena_pages: self.renderer.tile_count().div_ceil(2048),
            arena_vertices: self.last_stats.voxel_triangles.saturating_mul(3),
            shadow_redraws: self.renderer.shadow_stats().redraws,
        })
    }

    fn set_vsync(&mut self, on: bool) -> String {
        self.renderer.set_vsync(on);
        if on {
            "metal-vsync".into()
        } else {
            "metal-immediate".into()
        }
    }

    fn render_size(&self) -> ([u32; 2], Option<&str>) {
        (self.renderer.render_size(), None)
    }

    fn window_pixels(&self) -> u64 {
        u64::from(self.window_size[0]) * u64::from(self.window_size[1])
    }

    fn capabilities(&self) -> HostCapabilities {
        HostCapabilities {
            weather: true,
            water_refraction: true,
            shadows: true,
            first_person_hand: true,
            cracks: true,
            breach_texture: self.renderer.has_breach_texture(),
            particles: true,
            monitors: true,
            attached_spaces: true,
            ..HostCapabilities::baseline()
        }
    }

    fn clear_world_residuals(&mut self) {
        env::clear_env(&mut self.renderer);
        self.fx_clear_world_residuals();
    }
    fn update_weather(
        &mut self,
        w: &mut crate::voxel_view::WeatherView,
        g: &VoxelGame,
        eye: DVec3,
        dt: f32,
    ) {
        env::update_weather(&mut self.renderer, w, g, eye, dt);
    }
    fn set_submerged(&mut self, g: &VoxelGame, eye: DVec3) {
        env::set_submerged(&mut self.renderer, g, eye);
    }
    fn has_breach_texture(&self) -> bool {
        self.renderer.has_breach_texture()
    }
    fn upload_world_frame(&mut self, g: &mut VoxelGame, o: &mut FrameOutput) -> bool {
        self.fx_upload_world_frame(g, o)
    }
    fn update_particles(
        &mut self,
        p: &mut crate::particles::ParticleHost,
        g: &VoxelGame,
        e: &[FxEvent],
        dt: f32,
    ) {
        self.fx_update_particles(p, g, e, dt);
    }
    fn update_hand(&mut self, h: &mut crate::hand::Hand, g: &VoxelGame, v: crate::hand::View<'_>) {
        self.fx_update_hand(h, g, v);
    }
    fn set_spectacles(&mut self, g: &VoxelGame, dt: f32) {
        self.fx_set_spectacles(g, dt);
    }
    fn draw_moving(
        &mut self,
        m: &mut crate::moving::Moving,
        g: &mut VoxelGame,
        a: &[ActorRenderInstance],
        f: &Frame<'_>,
    ) {
        self.fx_draw_moving(m, g, a, f);
    }
    fn draw_cracks(&mut self, g: &VoxelGame, o: &FrameOutput, cmd: bool, others: &[DigMark]) {
        self.fx_draw_cracks(g, o, cmd, others);
    }
    fn set_breach(&mut self, cells: &[BlockPos]) {
        self.fx_set_breach(cells);
    }
}
