//! 非 macOS 平台的占位后端实现，保证全工作区跨平台编译通过。
use std::path::{Path, PathBuf};

use mw_scene::scene::Frame;
use raw_window_handle::HasWindowHandle;

use crate::mesh_convert::RawWorldVertex;
use crate::origin::{Coord, RenderOrigin};
use crate::shot_queue::ShotOutcome;
use crate::tiles::TileSet;
use crate::types::{FogConfig, FrameStats, MetalReport, UpscaleMode, VoxelVertex};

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

    pub(crate) fn set_time_of_day(&mut self, _t: f32) {
        match *self {}
    }

    pub(crate) fn set_fog(&mut self, _fog: FogConfig) {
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
        _origin_blocks: [i64; 2],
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

    pub(crate) fn frame_interpolation(&self) -> bool {
        match *self {}
    }

    pub(crate) fn chunk_count(&self) -> usize {
        match *self {}
    }

    pub(crate) fn save_pipeline_archive(&self, _path: &Path) -> Result<(), String> {
        match *self {}
    }

    pub(crate) fn read_interpolated_rgba(&self) -> Result<Option<(u32, u32, Vec<u8>)>, String> {
        match *self {}
    }

    pub(crate) fn set_hand(&mut self, _draw: Option<crate::hand::HandDraw<'_>>) {
        match *self {}
    }
    pub(crate) fn set_hand_lamp(&mut self, _pos: [f64; 3], _emission: f32) {
        match *self {}
    }
    pub(crate) fn hand_lamp(&self) -> [f64; 4] {
        match *self {}
    }
    pub(crate) fn has_hand(&self) -> bool {
        match *self {}
    }
    pub(crate) fn set_crack_textures(&mut self, _s: u32, _l: &[Vec<u8>]) -> Result<(), String> {
        match *self {}
    }
    pub(crate) fn set_cracks(&mut self, _o: &[mw_scene::scene::crack::CrackOverlay]) {
        match *self {}
    }
    pub(crate) fn set_breach_texture(&mut self, _s: u32, _p: &[u8]) -> Result<(), String> {
        match *self {}
    }
    pub(crate) fn has_breach_texture(&self) -> bool {
        match *self {}
    }
    pub(crate) fn set_breach(&mut self, _c: &[[Coord; 3]]) {
        match *self {}
    }
    pub(crate) fn set_particles(&mut self, _p: &[mw_scene::voxel::particles::Particle]) {
        match *self {}
    }
    pub(crate) fn clear_particles(&mut self) {
        match *self {}
    }
    pub(crate) fn particle_count(&self) -> usize {
        match *self {}
    }
    pub(crate) fn set_energy(&mut self, _b: &[mw_scene::voxel::energy::EnergyBeam]) {
        match *self {}
    }
    pub(crate) fn energy_count(&self) -> usize {
        match *self {}
    }
    pub(crate) fn set_plumes(&mut self, _p: &[mw_scene::voxel::plume::Plume], _dt: f32) {
        match *self {}
    }
    pub(crate) fn clear_plumes(&mut self) {
        match *self {}
    }
    pub(crate) fn plume_count(&self) -> usize {
        match *self {}
    }
    pub(crate) fn set_monitors(&mut self, _m: Vec<mw_scene::voxel::monitor::Monitor>) {
        match *self {}
    }
    pub(crate) fn monitor_count(&self) -> usize {
        match *self {}
    }
    pub(crate) fn remove_space(&mut self, _id: mw_scene::voxel::SpaceId) {
        match *self {}
    }
    pub(crate) fn remove_space_chunk(&mut self, _id: mw_scene::voxel::SpaceId, _k: [Coord; 3]) {
        match *self {}
    }
    pub(crate) fn bend_space(
        &mut self,
        _id: mw_scene::voxel::SpaceId,
        _r: mw_scene::voxel::RingBend,
    ) {
        match *self {}
    }
    pub(crate) fn upload_space(
        &mut self,
        _id: mw_scene::voxel::SpaceId,
        _m: &[mw_scene::voxel::ChunkMesh],
    ) {
        match *self {}
    }
    pub(crate) fn hide_space(&mut self, _id: mw_scene::voxel::SpaceId) {
        match *self {}
    }
    pub(crate) fn place_space(
        &mut self,
        _id: mw_scene::voxel::SpaceId,
        _p: mw_scene::voxel::Placement,
        _c: bool,
    ) {
        match *self {}
    }
    pub(crate) fn space_count(&self) -> usize {
        match *self {}
    }
    pub(crate) fn set_dynamic_meshes(&mut self, _m: &[mw_scene::voxel::ChunkMesh]) {
        match *self {}
    }
    pub(crate) fn set_unseen_meshes(&mut self, _m: &[mw_scene::voxel::ChunkMesh]) {
        match *self {}
    }
    pub(crate) fn dynamic_mesh_count(&self) -> usize {
        match *self {}
    }
    pub(crate) fn has_part_shapes(&self) -> bool {
        match *self {}
    }
    pub(crate) fn set_part_shapes(&mut self, _m: &[mw_scene::voxel::MeshPart]) {
        match *self {}
    }
    pub(crate) fn set_parts(&mut self, _f: &mw_scene::voxel::parts::PartFrame) {
        match *self {}
    }
    pub(crate) fn set_turned(&mut self, _c: &[(mw_scene::scene::Cube, glam::Quat)]) {
        match *self {}
    }
    pub(crate) fn turned_count(&self) -> usize {
        match *self {}
    }
    pub(crate) fn clear_world_residuals(&mut self) {
        match *self {}
    }
}
