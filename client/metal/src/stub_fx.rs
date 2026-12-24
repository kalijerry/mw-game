//! 非 macOS 平台 D2（#4313）占位后端方法实现，保证全工作区跨平台编译且 `stub.rs` ≤ 300 行。

use super::origin::Coord;
use super::stub::Backend;

impl Backend {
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
