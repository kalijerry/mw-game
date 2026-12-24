//! macOS 原生 `Metal` 渲染宿主适配器：将 [`mw_metal::Renderer`] 接入 [`RenderHost`]。
//!
//! 除基线契约外已接入方向光阴影贴图、天气过渡与云雨雪、水体反射/折射近似与水下/熔岩浸没后处理
//! （环境桥接逻辑见 `metal_host_env.rs`）；其余特效按默认 no-op 降级。

use super::{
    metal_host_env as env, metal_host_quality as mq, HostCapabilities, HostDrawTimes,
    HostGenerationMode, HostGenerationState, HostPassTime, HostPresented, HostQuality,
    HostQualityOutcome, HostShaderTier, HostUpscaleMethod, HostVoxelStats, RenderHost,
};
use glam::DVec3;
use mw_metal::{FogConfig, FrameStats, GpuInfoSnapshot, Renderer, TileSet};
use mw_scene::{scene::Frame, voxel::ChunkMesh};
use mw_telemetry::GpuInfo;
use mw_world::Coord;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Instant,
};
use winit::window::Window;

/// 持有 `mw_metal::Renderer` 的原生 Metal 渲染宿主适配器。
pub(crate) struct MetalHost {
    renderer: Renderer,
    time_of_day: f32,
    window_size: [u32; 2],
    last_stats: FrameStats,
    last_draw_times: HostDrawTimes,
    tiles_source: Option<u64>,
    pending_textures: egui::TexturesDelta,
    quality: mq::MetalQualityState,
}

impl MetalHost {
    /// 打开绑定到原生窗口的 Metal 渲染宿主。
    pub(crate) fn window(window: Arc<Window>, size: [u32; 2], vsync: bool) -> Result<Self, String> {
        let safe_size = [size[0].max(1), size[1].max(1)];
        let renderer = Renderer::window(&*window, safe_size, vsync)?;
        Ok(Self {
            renderer,
            time_of_day: 0.5,
            window_size: safe_size,
            last_stats: FrameStats::default(),
            last_draw_times: HostDrawTimes::default(),
            tiles_source: None,
            pending_textures: egui::TexturesDelta::default(),
            quality: mq::MetalQualityState::default(),
        })
    }
}

/// 将 `mw_metal::GpuInfoSnapshot` 逐字段转入 `mw_telemetry::GpuInfo`。
pub(super) fn map_gpu_info(s: GpuInfoSnapshot) -> GpuInfo {
    GpuInfo {
        name: s.name,
        vendor_id: s.vendor_id,
        device_id: s.device_id,
        device_type: s.device_type,
        backend: s.backend,
        driver: s.driver,
        driver_info: s.driver_info,
        limits: s.limits,
    }
}

/// 按水平视距（区块）计算默认距离雾起止范围（与 `voxel_view::fit_fog` 基线一致）。
pub(super) fn fit_fog_range(radius_chunks: i32) -> FogConfig {
    let reach = radius_chunks.max(1) as f32 * 16.0;
    FogConfig {
        start: reach * 0.55,
        end: reach * 0.9,
        enabled: true,
    }
}

/// 合并暂存的 `egui` 纹理增量，保证旧增量先于新增量应用。
pub(super) fn merge_textures_delta(
    pending: &mut egui::TexturesDelta,
    newer: egui::TexturesDelta,
) -> egui::TexturesDelta {
    if pending.is_empty() {
        return newer;
    }
    let mut merged = std::mem::take(pending);
    merged.append(newer);
    merged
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
        self.renderer.set_fog(fit_fog_range(radius_chunks));
    }
    fn set_fog_range(&mut self, near: f32, far: f32) {
        self.renderer.set_fog(FogConfig {
            start: near,
            end: far,
            enabled: true,
        });
    }
    fn follow(&mut self, _eye: DVec3) {}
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
        self.renderer.set_tiles(&TileSet::new(size, layers))?;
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
        if on { "metal-vsync" } else { "metal-immediate" }.into()
    }
    fn render_size(&self) -> ([u32; 2], Option<&str>) {
        (self.renderer.render_size(), self.quality.upscale_failed())
    }
    fn window_pixels(&self) -> u64 {
        u64::from(self.window_size[0]) * u64::from(self.window_size[1])
    }
    fn capabilities(&self) -> HostCapabilities {
        HostCapabilities {
            weather: true,
            water_refraction: true,
            shadows: true,
            ..mq::capabilities(self.renderer.report())
        }
    }
    fn clear_world_residuals(&mut self) {
        env::clear_env(&mut self.renderer);
    }
    fn update_weather(
        &mut self,
        weather: &mut crate::voxel_view::WeatherView,
        game: &mw_play::VoxelGame,
        eye: DVec3,
        dt: f32,
    ) {
        env::update_weather(&mut self.renderer, weather, game, eye, dt);
    }
    fn set_submerged(&mut self, game: &mw_play::VoxelGame, eye: DVec3) {
        env::set_submerged(&mut self.renderer, game, eye);
    }
    fn active_tier(&mut self) -> HostShaderTier {
        mq::map_tier_from_metal(self.renderer.tier())
    }
    fn is_layered(&mut self) -> bool {
        self.renderer.is_layered()
    }
    fn set_shader_tier(&mut self, tier: HostShaderTier) -> Result<(), String> {
        self.renderer.set_tier(mq::map_tier_to_metal(tier))
    }
    fn apply_quality(&mut self, quality: HostQuality) -> HostQualityOutcome {
        self.quality.apply_quality(&mut self.renderer, quality)
    }
    fn upscale_method(&self) -> Option<HostUpscaleMethod> {
        self.quality.upscale_method(&self.renderer)
    }
    fn upscale_refused(&self) -> Option<&str> {
        self.quality.upscale_refused(&self.renderer)
    }
    fn generating(&self) -> bool {
        self.renderer.frame_interpolation()
    }
    fn frame_generation_problem(&self) -> Option<&str> {
        self.renderer.frame_generation_problem()
    }
    fn install_frame_generator(&mut self, _prefer_native: bool) -> Result<(), String> {
        self.renderer.set_frame_interpolation(true)
    }
    fn set_generation_limit(&mut self, limit: Option<u32>) {
        self.renderer.set_generation_limit(limit);
    }
    fn set_generation_mode(&mut self, mode: HostGenerationMode) {
        self.renderer
            .set_generation_mode(mq::map_gen_mode_to_metal(mode));
    }
    fn generation_state(&self) -> Option<HostGenerationState> {
        self.renderer
            .generation_state()
            .map(mq::map_gen_state_from_metal)
    }
    fn presented(&self) -> Option<HostPresented> {
        self.renderer.presented().map(mq::map_presented_from_metal)
    }
    fn presented_gaps(&self) -> Option<[f32; 2]> {
        self.renderer.presented_gaps()
    }
    fn remove_frame_generator(&mut self) {
        self.renderer.remove_frame_generator();
    }
}
