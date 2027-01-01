//! 将窗口渲染器接入桌面渲染宿主。

use super::{
    wgpu_host_quality as quality, wgpu_map as map, HostCapabilities, HostDrawTimes,
    HostGenerationMode, HostGenerationState, HostPassTime, HostPresented, HostQuality,
    HostQualityOutcome, HostShaderTier, HostUpscaleMethod, HostVoxelStats, RenderHost,
};
use glam::DVec3;
use mw_graphics::{Renderer, UpscaleMethod, WindowRenderer};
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
};
use winit::window::Window;

/// 持有 `mw_graphics::Renderer` 的 `wgpu` 渲染宿主适配器。
pub(crate) struct WgpuHost(WindowRenderer, bool, UpscaleMethod);

impl WgpuHost {
    pub(crate) fn new(renderer: WindowRenderer, overridden: bool, startup: UpscaleMethod) -> Self {
        Self(renderer, overridden, startup)
    }
}

impl RenderHost for WgpuHost {
    fn backend_name(&self) -> &'static str {
        "wgpu"
    }
    fn backend_override(&self) -> bool {
        self.1
    }
    fn resize(&mut self, size: [u32; 2]) {
        self.0.resize(size);
    }

    fn suspend_window(&mut self) {
        self.0.suspend_window();
    }

    fn resume_window(&mut self, window: Arc<Window>, size: [u32; 2]) -> Result<(), String> {
        self.0.resume_window(window, size)
    }

    fn time_of_day(&self) -> f32 {
        self.0.time_of_day
    }
    fn set_time_of_day(&mut self, time: f32) {
        self.0.time_of_day = time;
    }

    fn fit_fog(&mut self, radius_chunks: i32) {
        crate::voxel_view::fit_fog(&mut self.0, radius_chunks);
    }

    fn set_fog_range(&mut self, near: f32, far: f32) {
        if let Some((voxels, _)) = self.0.voxels() {
            voxels.fog = [near, far];
        }
    }

    fn follow(&mut self, eye: DVec3) {
        self.0.follow(eye);
    }

    fn upload_chunks(&mut self, removed: &[[Coord; 3]], meshes: &[ChunkMesh]) {
        if let Some((voxels, device)) = self.0.voxels() {
            for &key in removed {
                voxels.remove(key);
            }
            voxels.upload(device, meshes);
        }
    }

    fn voxels_ready(&self) -> bool {
        self.0.voxel_stats().is_some()
    }

    fn apply_egui_textures(&mut self, delta: egui::TexturesDelta) {
        self.0.apply_egui_textures(delta);
    }

    fn flush(&mut self) {
        self.0.flush();
    }

    fn draw(
        &mut self,
        frame: &Frame<'_>,
        ctx: &egui::Context,
        full: egui::FullOutput,
        screenshot: Option<&Path>,
    ) -> Result<(), String> {
        crate::far_view::prepare(frame, self.0.render_size().0, false);
        self.0.draw(frame, ctx, full, screenshot)
    }

    fn take_shots(&mut self) -> Vec<(PathBuf, Result<(), String>)> {
        self.0.poll_shots()
    }

    fn gpu_info(&self) -> GpuInfo {
        map::map_gpu_info(self.0.gpu_report())
    }

    fn gpu_ms(&self) -> Option<f32> {
        self.0.gpu_ms()
    }

    fn gpu_passes(&self) -> Vec<HostPassTime> {
        map::map_pass_times(self.0.gpu_passes())
    }

    fn draw_times(&self) -> HostDrawTimes {
        map::map_draw_times(self.0.draw_times())
    }

    fn voxel_stats(&self) -> Option<HostVoxelStats> {
        self.0.voxel_stats().map(map::map_voxel_stats)
    }

    fn set_vsync(&mut self, on: bool) -> String {
        self.0.set_vsync(on)
    }

    fn render_size(&self) -> ([u32; 2], Option<&str>) {
        self.0.render_size()
    }

    fn window_pixels(&self) -> u64 {
        self.0.window_pixels()
    }

    fn capabilities(&self) -> HostCapabilities {
        HostCapabilities {
            shader_tiers: true,
            weather: true,
            water_refraction: true,
            shadows: true,
            first_person_hand: true,
            cracks: true,
            breach_texture: self.0.has_breach_texture(),
            particles: true,
            monitors: true,
            attached_spaces: true,
            upscale: true,
            framegen: true,
            peek: true,
        }
    }

    fn clear_world_residuals(&mut self) {
        crate::voxel_app::backdrop::clear_world_residuals(&mut self.0);
    }

    fn active_tier(&mut self) -> HostShaderTier {
        self.0
            .voxels()
            .map_or(HostShaderTier::Baseline, |(v, _)| map::map_tier(v.tier()))
    }

    fn needs_smoothing(&mut self) -> bool {
        self.0.voxels().is_some_and(|(v, _)| v.smoothed())
    }

    fn has_breach_texture(&self) -> bool {
        self.0.has_breach_texture()
    }

    fn sync_top_effects(&mut self, game: &VoxelGame) {
        self.0.shutter_dimension(game.active_dimension().as_str());
        crate::top_effects::sync(&mut self.0, game);
    }
    fn upload_world_frame(&mut self, game: &mut VoxelGame, out: &mut FrameOutput) -> bool {
        crate::voxel_view::upload(&mut self.0, game, out)
    }

    fn update_weather(
        &mut self,
        weather: &mut crate::voxel_view::WeatherView,
        game: &VoxelGame,
        eye: DVec3,
        dt: f32,
    ) {
        weather.update(&mut self.0, game, eye, dt);
    }

    fn update_particles(
        &mut self,
        particles: &mut crate::particles::ParticleHost,
        game: &VoxelGame,
        events: &[FxEvent],
        dt: f32,
    ) {
        particles.update(&mut self.0, game, events, dt);
    }

    fn update_hand(
        &mut self,
        hand: &mut crate::hand::Hand,
        game: &VoxelGame,
        view: crate::hand::View<'_>,
    ) {
        hand.update(&mut self.0, game, view);
    }

    fn set_submerged(&mut self, state: crate::voxel_view::Immersion) {
        state.apply(&mut self.0);
    }

    fn set_spectacles(&mut self, game: &VoxelGame, dt: f32) {
        crate::voxel_view::set_spectacles(&mut self.0, game, dt);
    }

    fn draw_moving(
        &mut self,
        moving: &mut crate::moving::Moving,
        game: &mut VoxelGame,
        actors: &[ActorRenderInstance],
        frame: &Frame<'_>,
    ) {
        moving.draw(&mut self.0, game, actors, frame);
    }

    fn draw_cracks(
        &mut self,
        game: &VoxelGame,
        out: &FrameOutput,
        in_command: bool,
        others: &[DigMark],
    ) {
        crate::voxel_app::players::draw_cracks(&mut self.0, game, out, in_command, others);
    }

    fn set_breach(&mut self, cells: &[BlockPos]) {
        #[cfg(feature = "factory")]
        {
            crate::voxel_view::set_breach(&mut self.0, cells);
        }
        #[cfg(not(feature = "factory"))]
        let _ = cells;
    }

    fn apply_peek(&mut self, peek: &mut crate::overlay::Peeker) {
        peek.apply(&mut self.0);
    }

    fn apply_quality(&mut self, q: HostQuality) -> HostQualityOutcome {
        quality::apply_quality(&mut self.0, q, self.2)
    }
    fn startup_upscale(&self) -> HostUpscaleMethod {
        map::map_upscale(self.2)
    }
    fn upscale_method(&self) -> Option<HostUpscaleMethod> {
        self.0.upscale_method().map(map::map_upscale)
    }
    fn generating(&self) -> bool {
        self.0.generating()
    }
    fn frame_generation_problem(&self) -> Option<&str> {
        self.0.frame_generation_problem()
    }
    fn install_frame_generator(&mut self, prefer_native: bool) -> Result<(), String> {
        quality::install_frame_generator(&mut self.0, prefer_native)
    }
    fn set_generation_limit(&mut self, limit: Option<u32>) {
        self.0.set_generation_limit(limit);
    }
    fn set_generation_mode(&mut self, mode: HostGenerationMode) {
        self.0.set_generation_mode(map::map_gen_mode(mode));
    }
    fn generation_state(&self) -> Option<HostGenerationState> {
        self.0.generation_state().map(map::map_gen_state)
    }
    fn presented(&self) -> Option<HostPresented> {
        self.0.presented().map(map::map_presented)
    }
    fn presented_gaps(&self) -> Option<[f32; 2]> {
        self.0.presented_gaps()
    }
    fn remove_frame_generator(&mut self) {
        self.0.remove_frame_generator();
    }
    fn window_renderer(&mut self) -> Option<&mut WindowRenderer> {
        Some(&mut self.0)
    }
    fn as_wgpu(&self) -> Option<&Renderer> {
        Some(&self.0)
    }
    fn as_wgpu_mut(&mut self) -> Option<&mut Renderer> {
        Some(&mut self.0)
    }
}
