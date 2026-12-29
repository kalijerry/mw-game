//! `Backend` 对手部、裂纹/漏风、粒子/光束/白汽/监控屏与附着空间/移动实体的转发接线。

use glam::Quat;
use mw_scene::scene::crack::CrackOverlay;
use mw_scene::scene::Cube;
use mw_scene::voxel::energy::EnergyBeam;
use mw_scene::voxel::monitor::Monitor;
use mw_scene::voxel::particles::Particle;
use mw_scene::voxel::parts::PartFrame;
use mw_scene::voxel::plume::Plume;
use mw_scene::voxel::{ChunkMesh, MeshPart, Placement, RingBend, SpaceId};

use super::Backend;
use crate::hand::HandDraw;
use crate::origin::Coord;

impl Backend {
    pub(crate) fn set_hand(&mut self, draw: Option<HandDraw<'_>>) {
        self.hand.set_hand(&self.device.raw, draw);
    }
    pub(crate) fn set_hand_lamp(&mut self, pos: [f64; 3], emission: f32) {
        self.hand_lamp = [pos[0], pos[1], pos[2], f64::from(emission)];
    }
    pub(crate) fn hand_lamp(&self) -> [f64; 4] {
        self.hand_lamp
    }
    pub(crate) fn has_hand(&self) -> bool {
        self.hand.has_hand()
    }
    pub(crate) fn set_crack_textures(
        &mut self,
        size: u32,
        layers: &[Vec<u8>],
    ) -> Result<(), String> {
        self.cracks
            .set_crack_textures(&self.device.raw, size, layers)
    }
    pub(crate) fn set_cracks(&mut self, overlays: &[CrackOverlay]) {
        self.cracks.set_cracks(overlays);
    }
    pub(crate) fn set_breach_texture(&mut self, size: u32, pixels: &[u8]) -> Result<(), String> {
        self.cracks
            .set_breach_texture(&self.device.raw, size, pixels)
    }
    pub(crate) fn has_breach_texture(&self) -> bool {
        self.cracks.has_breach_texture()
    }
    pub(crate) fn set_breach(&mut self, cells: &[[Coord; 3]]) {
        self.cracks.set_breach(cells);
    }
    pub(crate) fn set_particles(&mut self, list: &[Particle]) {
        self.fx.set_particles(list);
    }
    pub(crate) fn clear_particles(&mut self) {
        self.fx.clear_particles();
    }
    pub(crate) fn particle_count(&self) -> usize {
        self.fx.particle_count()
    }
    pub(crate) fn set_energy(&mut self, beams: &[EnergyBeam]) {
        self.fx.set_energy(beams);
    }
    pub(crate) fn energy_count(&self) -> usize {
        self.fx.energy_count()
    }
    pub(crate) fn set_plumes(&mut self, plumes: &[Plume], dt: f32) {
        self.fx.set_plumes(plumes, dt);
    }
    pub(crate) fn clear_plumes(&mut self) {
        self.fx.clear_plumes();
    }
    pub(crate) fn plume_count(&self) -> usize {
        self.fx.plume_count()
    }
    pub(crate) fn set_monitors(&mut self, monitors: Vec<Monitor>) {
        self.fx.set_monitors(monitors);
    }
    pub(crate) fn monitor_count(&self) -> usize {
        self.fx.monitor_count()
    }
    pub(crate) fn remove_space(&mut self, id: SpaceId) {
        self.attached.remove_space(id);
    }
    pub(crate) fn remove_space_chunk(&mut self, id: SpaceId, key: [Coord; 3]) {
        self.attached.remove_space_chunk(id, key);
    }
    pub(crate) fn bend_space(&mut self, id: SpaceId, ring: RingBend) {
        self.attached.bend_space(id, ring);
    }
    pub(crate) fn upload_space(&mut self, id: SpaceId, meshes: &[ChunkMesh]) {
        self.attached.upload_space(&self.device.raw, id, meshes);
    }
    pub(crate) fn hide_space(&mut self, id: SpaceId) {
        self.attached.hide_space(id);
    }
    pub(crate) fn place_space(&mut self, id: SpaceId, place: Placement, cut: bool) {
        self.attached.place_space(id, place, cut);
    }
    pub(crate) fn space_count(&self) -> usize {
        self.attached.space_count()
    }
    pub(crate) fn set_dynamic_meshes(&mut self, meshes: &[ChunkMesh]) {
        self.attached.set_dynamic_meshes(meshes);
    }
    pub(crate) fn set_unseen_meshes(&mut self, meshes: &[ChunkMesh]) {
        self.attached.set_unseen_meshes(meshes);
    }
    pub(crate) fn dynamic_mesh_count(&self) -> usize {
        self.attached.dynamic_mesh_count()
    }
    pub(crate) fn has_part_shapes(&self) -> bool {
        self.attached.has_part_shapes()
    }
    pub(crate) fn set_part_shapes(&mut self, meshes: &[MeshPart]) {
        self.attached.set_part_shapes(&self.device.raw, meshes);
    }
    pub(crate) fn set_parts(&mut self, frame: &PartFrame) {
        self.attached.set_parts(frame);
    }
    pub(crate) fn set_turned(&mut self, cubes: &[(Cube, Quat)]) {
        self.attached.set_turned(cubes);
    }
    pub(crate) fn turned_count(&self) -> usize {
        self.attached.turned_count()
    }
    pub(crate) fn encode_world_fx(
        &self,
        encoder: &objc2::runtime::ProtocolObject<dyn objc2_metal::MTLRenderCommandEncoder>,
        eye_world: glam::DVec3,
    ) {
        self.attached.encode(
            &self.device.raw,
            encoder,
            self.world_voxels.tiles(),
            self.shadow.texture(),
            self.hand_lamp,
            self.origin,
            self.wireframe,
        );
        self.cracks.encode(&self.device.raw, encoder, self.origin);
        self.fx.encode(
            &self.device.raw,
            encoder,
            self.world_voxels.tiles(),
            self.origin,
            eye_world,
        );
    }

    pub(crate) fn clear_world_residuals(&mut self) {
        self.hand.set_hand(&self.device.raw, None);
        self.hand_lamp = [0.0; 4];
        self.cracks.clear_residuals();
        self.fx.clear_residuals();
        self.attached.clear_residuals();
    }

    pub(crate) fn set_shadow_quality(&mut self, q: crate::shadow::ShadowQuality) {
        self.shadow.set_quality(&self.device.raw, q);
    }
    pub(crate) fn set_shadow_config(&mut self, config: crate::shadow::ShadowConfig) {
        self.shadow.set_config(&self.device.raw, config);
    }
    pub(crate) fn shadow_stats(&self) -> crate::shadow::ShadowStats {
        self.shadow.stats()
    }
    pub(crate) fn set_weather(&mut self, state: crate::weather::WeatherState) {
        self.weather.set_state(state);
    }
    pub(crate) fn set_rain_cover(&mut self, heights: &[f32], snow_bits: &[u32]) {
        self.weather.set_cover(heights, snow_bits);
    }
    pub(crate) fn set_sky_override(&mut self, sky: Option<mw_scene::voxel::sky::SkyState>) {
        self.sky_override = sky;
    }
    pub(crate) fn set_submerged(&mut self, state: crate::water_fx::SubmergedState) {
        self.water_fx.set_state(state);
    }
    pub(crate) fn set_clouds_enabled(&mut self, on: bool) {
        self.weather.set_clouds_enabled(on);
    }
}
