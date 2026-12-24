//! macOS 原生 Metal 后端主控：单 `MTLCommandBuffer` 串联 3D、体素、MetalFX 与 `egui`。
mod draw;
mod pass;
mod status;

use std::path::{Path, PathBuf};
use std::time::Instant;

use mw_scene::scene::Frame;
use mw_scene::voxel::sky::SkyState;
use objc2::runtime::ProtocolObject;
use objc2_metal::{MTLCommandBuffer, MTLCommandEncoder, MTLCommandQueue};
use raw_window_handle::HasWindowHandle;

use crate::device::MetalDevice;
use crate::hud::HudPass;
use crate::mesh_convert::RawWorldVertex;
use crate::metalfx::MetalFxEngine;
use crate::origin::{Coord, RenderOrigin};
use crate::scene::{SceneEnv, ScenePass, SceneUniforms};
use crate::shadow::{ShadowConfig, ShadowPass, ShadowQuality, ShadowStats};
use crate::shot_queue::{ShotOutcome, ShotQueue};
use crate::surface::{readback_rgba, write_png, Surface};
use crate::targets::{CameraHistory, Targets};
use crate::tier::{FrameGenTracker, GenerationMode, Tier};
use crate::tiles::TileSet;
use crate::types::{FogConfig, FrameStats, MetalReport, UpscaleMode, VoxelVertex};
use crate::voxel::VoxelStore;
use crate::water_fx::{SubmergedState, WaterFxPass};
use crate::weather::{WeatherPass, WeatherState};
use crate::world_voxel::WorldVoxelStore;

use self::pass::{compute_render_size, copy_texture, make_scene_pass};

/// macOS 原生 Metal 渲染后端状态。
pub(crate) struct Backend {
    device: MetalDevice,
    surface: Surface,
    targets: Targets,
    scene: ScenePass,
    voxels: VoxelStore,
    world_voxels: WorldVoxelStore,
    shadow: ShadowPass,
    weather: WeatherPass,
    water_fx: WaterFxPass,
    hud: HudPass,
    metalfx: MetalFxEngine,
    history: CameraHistory,
    origin: RenderOrigin,
    shots: ShotQueue,
    render_scale: f32,
    upscale_mode: UpscaleMode,
    tier: Tier,
    frame_interpolation: bool,
    framegen: FrameGenTracker,
    wireframe: bool,
    time_of_day: f32,
    sky_override: Option<SkyState>,
    fog: FogConfig,
    last_interpolated: bool,
}

impl Backend {
    pub(crate) fn window<W: HasWindowHandle>(
        handle: &W,
        size: [u32; 2],
        vsync: bool,
        archive_path: Option<&Path>,
    ) -> Result<Self, String> {
        let device = MetalDevice::open(archive_path)?;
        let surface = Surface::window(&device.raw, handle, size, vsync)?;
        Self::finish_init(device, surface)
    }

    pub(crate) fn offscreen(size: [u32; 2], archive_path: Option<&Path>) -> Result<Self, String> {
        let device = MetalDevice::open(archive_path)?;
        let surface = Surface::offscreen(&device.raw, size)?;
        Self::finish_init(device, surface)
    }

    fn finish_init(device: MetalDevice, surface: Surface) -> Result<Self, String> {
        let output_size = surface.size();
        let targets = Targets::new(&device.raw, output_size, output_size)?;
        let scene = ScenePass::new(&device)?;
        let voxels = VoxelStore::new(&device)?;
        let world_voxels = WorldVoxelStore::new(&device)?;
        let shadow = ShadowPass::new(&device)?;
        let weather = WeatherPass::new(&device)?;
        let water_fx = WaterFxPass::new(&device)?;
        let hud = HudPass::new(&device)?;
        device.persist_archive_if_configured();
        let metalfx = MetalFxEngine::new(output_size, output_size);
        Ok(Self {
            device,
            surface,
            targets,
            scene,
            voxels,
            world_voxels,
            shadow,
            weather,
            water_fx,
            hud,
            metalfx,
            history: CameraHistory::default(),
            origin: RenderOrigin::default(),
            shots: ShotQueue::default(),
            render_scale: 1.0,
            upscale_mode: UpscaleMode::Off,
            tier: Tier::Baseline,
            frame_interpolation: false,
            framegen: FrameGenTracker::default(),
            wireframe: false,
            time_of_day: 0.5,
            sky_override: None,
            fog: FogConfig::default(),
            last_interpolated: false,
        })
    }

    pub(crate) fn resize(&mut self, size: [u32; 2]) {
        self.surface.resize(&self.device.raw, size);
        let _ = self.rebuild_targets_and_fx();
    }

    pub(crate) fn set_vsync(&mut self, on: bool) {
        self.surface.set_vsync(on);
    }

    pub(crate) fn set_upscale(&mut self, scale: f32, mode: UpscaleMode) {
        self.render_scale = scale.clamp(0.25, 1.0);
        self.upscale_mode = mode;
        let _ = self.rebuild_targets_and_fx();
    }

    pub(crate) fn set_tier(&mut self, tier: Tier) -> Result<(), String> {
        self.tier = tier;
        Ok(())
    }

    pub(crate) fn tier(&self) -> Tier {
        self.tier
    }

    pub(crate) fn set_frame_interpolation(&mut self, on: bool) -> Result<(), String> {
        if !on {
            self.remove_frame_generator();
            return Ok(());
        }
        if !self.device.report.metalfx_frame_interpolation {
            let err = "当前系统或 GPU 不支持 MTLFXFrameInterpolator".to_string();
            self.frame_interpolation = false;
            self.last_interpolated = false;
            self.framegen.set_problem(err.clone());
            return Err(err);
        }
        self.frame_interpolation = true;
        self.last_interpolated = false;
        self.rebuild_targets_and_fx()?;
        self.framegen.set_enabled(true);
        Ok(())
    }

    pub(crate) fn set_generation_limit(&mut self, limit: Option<u32>) {
        self.framegen.set_limit(limit);
    }

    pub(crate) fn set_generation_mode(&mut self, mode: GenerationMode) {
        self.framegen.set_mode(mode);
    }

    pub(crate) fn remove_frame_generator(&mut self) {
        self.frame_interpolation = false;
        self.last_interpolated = false;
        self.framegen.remove();
        let _ = self.rebuild_targets_and_fx();
    }

    pub(crate) fn set_time_of_day(&mut self, t: f32) {
        self.time_of_day = t;
    }

    pub(crate) fn set_fog(&mut self, fog: FogConfig) {
        self.fog = fog;
    }

    pub(crate) fn set_wireframe(&mut self, on: bool) {
        self.wireframe = on;
    }

    pub(crate) fn wireframe(&self) -> bool {
        self.wireframe
    }

    pub(crate) fn render_origin(&self) -> RenderOrigin {
        self.origin
    }

    pub(crate) fn set_tiles(&mut self, tiles: &TileSet) -> Result<(), String> {
        self.world_voxels.set_tiles(&self.device.raw, tiles)
    }

    pub(crate) fn tile_count(&self) -> usize {
        self.world_voxels.tile_count()
    }

    pub(crate) fn upload_chunk(
        &mut self,
        key: [Coord; 3],
        revision: u64,
        vertices: &[VoxelVertex],
        indices: &[u32],
    ) -> bool {
        self.voxels
            .upload_chunk(&self.device.raw, key, revision, vertices, indices)
    }

    pub(crate) fn remove_chunk(&mut self, key: [Coord; 3]) -> bool {
        self.voxels.remove_chunk(key)
    }

    pub(crate) fn upload_chunk_mesh(&mut self, mesh: &mw_scene::voxel::ChunkMesh) -> bool {
        self.world_voxels.upload_scene_mesh(&self.device.raw, mesh)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn upload_chunk_layers(
        &mut self,
        key: [Coord; 3],
        revision: u64,
        opaque_verts: &[RawWorldVertex],
        opaque_indices: &[u32],
        trans_verts: &[RawWorldVertex],
        trans_indices: &[u32],
    ) -> bool {
        self.world_voxels.upload_raw_layers(
            &self.device.raw,
            key,
            revision,
            opaque_verts,
            opaque_indices,
            trans_verts,
            trans_indices,
        )
    }

    pub(crate) fn remove_chunk_mesh(&mut self, key: [Coord; 3]) -> bool {
        self.world_voxels.remove_chunk(key)
    }

    pub(crate) fn world_chunk_count(&self) -> usize {
        self.world_voxels.chunk_count()
    }

    pub(crate) fn request_screenshot(&mut self, path: PathBuf) {
        self.shots.request(path);
    }

    pub(crate) fn take_shot_outcomes(&mut self) -> Vec<ShotOutcome> {
        self.shots.take_outcomes()
    }

    pub(crate) fn set_shadow_quality(&mut self, q: ShadowQuality) {
        self.shadow.set_quality(&self.device.raw, q);
    }

    pub(crate) fn set_shadow_config(&mut self, config: ShadowConfig) {
        self.shadow.set_config(&self.device.raw, config);
    }

    pub(crate) fn shadow_stats(&self) -> ShadowStats {
        self.shadow.stats()
    }

    pub(crate) fn set_weather(&mut self, state: WeatherState) {
        self.weather.set_state(state);
    }

    pub(crate) fn set_rain_cover(&mut self, heights: &[f32], snow_bits: &[u32]) {
        self.weather.set_cover(heights, snow_bits);
    }

    pub(crate) fn set_sky_override(&mut self, sky: Option<SkyState>) {
        self.sky_override = sky;
    }

    pub(crate) fn set_submerged(&mut self, state: SubmergedState) {
        self.water_fx.set_state(state);
    }

    pub(crate) fn set_clouds_enabled(&mut self, on: bool) {
        self.weather.set_clouds_enabled(on);
    }
}
