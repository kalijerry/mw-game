//! 非 macOS 平台的占位后端实现，保证全工作区跨平台编译通过。
use std::path::{Path, PathBuf};

use mw_scene::scene::Frame;
use raw_window_handle::HasWindowHandle;

use crate::mesh_convert::RawWorldVertex;
use crate::origin::{Coord, RenderOrigin};
use crate::shadow::{ShadowConfig, ShadowQuality, ShadowStats};
use crate::shot_queue::ShotOutcome;
use crate::tier::{GenerationMode, GenerationState, PresentedCounts, Tier};
use crate::tiles::TileSet;
use crate::types::{FogConfig, FrameStats, MetalReport, UpscaleMode, VoxelVertex};
use crate::water_fx::SubmergedState;
use crate::weather::WeatherState;

const UNSUPPORTED: &str = "原生 Metal 后端仅支持 macOS";

/// 非 macOS 平台上的空后端（不可构造，`window`/`offscreen` 恒返回错误）。
pub(crate) enum Backend {}

impl Backend {
    pub(crate) fn window<W: HasWindowHandle>(
        _handle: &W,
        _size: [u32; 2],
        _vsync: bool,
        _archive_path: Option<&Path>,
    ) -> Result<Self, String> {
        Err(UNSUPPORTED.into())
    }

    pub(crate) fn offscreen(_size: [u32; 2], _archive_path: Option<&Path>) -> Result<Self, String> {
        Err(UNSUPPORTED.into())
    }

    pub(crate) fn resize(&mut self, _size: [u32; 2]) {
        match *self {}
    }

    pub(crate) fn set_vsync(&mut self, _on: bool) {
        match *self {}
    }

    pub(crate) fn set_upscale(&mut self, _scale: f32, _mode: UpscaleMode) {
        match *self {}
    }

    pub(crate) fn set_frame_interpolation(&mut self, _on: bool) -> Result<(), String> {
        match *self {}
    }

    pub(crate) fn set_tier(&mut self, _tier: Tier) -> Result<(), String> {
        match *self {}
    }

    pub(crate) fn tier(&self) -> Tier {
        match *self {}
    }

    pub(crate) fn set_generation_limit(&mut self, _limit: Option<u32>) {
        match *self {}
    }

    pub(crate) fn set_generation_mode(&mut self, _mode: GenerationMode) {
        match *self {}
    }

    pub(crate) fn remove_frame_generator(&mut self) {
        match *self {}
    }

    pub(crate) fn set_time_of_day(&mut self, _t: f32) {
        match *self {}
    }

    pub(crate) fn set_fog(&mut self, _fog: FogConfig) {
        match *self {}
    }

    pub(crate) fn set_measure_gpu(&mut self, _on: bool) {
        match *self {}
    }

    pub(crate) fn set_wireframe(&mut self, _on: bool) {
        match *self {}
    }

    pub(crate) fn wireframe(&self) -> bool {
        match *self {}
    }

    pub(crate) fn render_origin(&self) -> RenderOrigin {
        match *self {}
    }

    pub(crate) fn set_tiles(&mut self, _tiles: &TileSet) -> Result<(), String> {
        match *self {}
    }

    pub(crate) fn tile_count(&self) -> usize {
        match *self {}
    }

    pub(crate) fn upload_chunk(
        &mut self,
        _key: [Coord; 3],
        _revision: u64,
        _vertices: &[VoxelVertex],
        _indices: &[u32],
    ) -> bool {
        match *self {}
    }

    pub(crate) fn remove_chunk(&mut self, _key: [Coord; 3]) -> bool {
        match *self {}
    }

    pub(crate) fn clear_scene_meshes(&mut self) {}

    pub(crate) fn has_scene_mesh(&self, _key: [i64; 3]) -> bool {
        false
    }

    pub(crate) fn upload_chunk_mesh(&mut self, _mesh: &mw_scene::voxel::ChunkMesh) -> bool {
        match *self {}
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn upload_chunk_layers(
        &mut self,
        _key: [Coord; 3],
        _revision: u64,
        _opaque_verts: &[RawWorldVertex],
        _opaque_indices: &[u32],
        _trans_verts: &[RawWorldVertex],
        _trans_indices: &[u32],
    ) -> bool {
        match *self {}
    }

    pub(crate) fn remove_chunk_mesh(&mut self, _key: [Coord; 3]) -> bool {
        match *self {}
    }

    pub(crate) fn world_chunk_count(&self) -> usize {
        match *self {}
    }

    pub(crate) fn request_screenshot(&mut self, _path: PathBuf) {
        match *self {}
    }

    pub(crate) fn take_shot_outcomes(&mut self) -> Vec<ShotOutcome> {
        match *self {}
    }

    pub(crate) fn set_armor_overlay(
        &mut self,
        _list: Option<&mw_scene::scene::armor_overlay::ArmorOverlayList>,
    ) {
        match *self {}
    }

    pub(crate) fn draw(
        &mut self,
        _frame: &Frame<'_>,
        _ctx: &egui::Context,
        _out: egui::FullOutput,
        _snapshot: Option<&Path>,
    ) -> Result<FrameStats, String> {
        match *self {}
    }

    pub(crate) fn report(&self) -> &MetalReport {
        match *self {}
    }

    pub(crate) fn wait_idle(&self) {
        match *self {}
    }

    pub(crate) fn size(&self) -> [u32; 2] {
        match *self {}
    }

    pub(crate) fn render_size(&self) -> [u32; 2] {
        match *self {}
    }

    pub(crate) fn upscale_mode(&self) -> UpscaleMode {
        match *self {}
    }

    pub(crate) fn upscale_active_mode(&self) -> UpscaleMode {
        match *self {}
    }

    pub(crate) fn upscale_refused(&self) -> Option<&str> {
        match *self {}
    }

    pub(crate) fn frame_interpolation(&self) -> bool {
        match *self {}
    }

    pub(crate) fn frame_generation_problem(&self) -> Option<&str> {
        match *self {}
    }

    pub(crate) fn generation_state(&self) -> Option<GenerationState> {
        match *self {}
    }

    pub(crate) fn presented(&self) -> Option<PresentedCounts> {
        match *self {}
    }

    pub(crate) fn presented_gaps(&self) -> Option<[f32; 2]> {
        match *self {}
    }

    pub(crate) fn chunk_count(&self) -> usize {
        match *self {}
    }

    pub(crate) fn allocated_bytes(&self) -> Option<u64> {
        match *self {}
    }

    pub(crate) fn save_pipeline_archive(&self, _path: &Path) -> Result<(), String> {
        match *self {}
    }

    pub(crate) fn read_interpolated_rgba(&self) -> Result<Option<(u32, u32, Vec<u8>)>, String> {
        match *self {}
    }

    pub(crate) fn set_shadow_quality(&mut self, _q: ShadowQuality) {
        match *self {}
    }

    pub(crate) fn set_shadow_config(&mut self, _config: ShadowConfig) {
        match *self {}
    }

    pub(crate) fn shadow_stats(&self) -> ShadowStats {
        match *self {}
    }

    pub(crate) fn set_weather(&mut self, _state: WeatherState) {
        match *self {}
    }

    pub(crate) fn set_rain_cover(&mut self, _heights: &[f32], _snow_bits: &[u32]) {
        match *self {}
    }

    pub(crate) fn set_sky_override(&mut self, _sky: Option<mw_scene::voxel::sky::SkyState>) {
        match *self {}
    }

    pub(crate) fn set_submerged(&mut self, _state: SubmergedState) {
        match *self {}
    }

    pub(crate) fn set_clouds_enabled(&mut self, _on: bool) {
        match *self {}
    }
}
