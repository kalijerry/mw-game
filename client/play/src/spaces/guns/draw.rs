//! 舰炮轨迹和海战瞬时画面，按世界区块交给已有的动态网格通道。

mod combat;
mod geometry;
mod water;

use super::{caliber, Effect, Kind};
use crate::VoxelGame;
use geometry::Draw;
use glam::{DVec3, Quat, Vec3};
use mw_gun_deck::{Land, Shot};
use mw_gunnery::{Flight, Medium, Terrain, WorldPoint, STEP_HZ};
use mw_scene::voxel::ChunkMesh;

/// 齐射时先保留进入画面的新效果。每种效果还有自己的几何数量上限。
const MAX_DRAW_EFFECTS: usize = 40;
const DETAIL_RANGE: f64 = 64.;
const DRAW_RANGE: f64 = 320.;

impl VoxelGame {
    pub(in crate::spaces) fn gun_meshes(&self, revision: u64) -> Vec<ChunkMesh> {
        let guns = &self.dim.spaces.guns;
        if guns.station.is_none() && guns.frame.shells.is_empty() && guns.effects.is_empty() {
            return Vec::new();
        }
        let blocks = self
            .block_tiles
            .get_or_init(|| self.tile_blocks().into_iter().collect());
        let tile = |key: &str| {
            blocks
                .get(key)
                .or_else(|| blocks.get("base:iron_block"))
                .map_or(0, |t| t[0])
        };
        let mut draw = Draw::new(revision, tile);
        if let Some((gun, pose)) = guns.station.and_then(|s| self.at_gun(s)) {
            if let Some(flight) = gun.launch(pose) {
                let land = Land {
                    world: self.dim.streamer.world(),
                    registry: &*self.registry,
                };
                draw.preview(flight, caliber(gun.heavy).spec().drag, &land);
            }
        }
        for shot in &guns.frame.shells {
            draw.shot(*shot, guns.elapsed);
        }
        let (eye, _) = self.gaze();
        for (effect, distance_sq) in guns
            .effects
            .iter()
            .rev()
            .filter_map(|effect| {
                let distance_sq = effect.at.distance_squared(eye);
                (distance_sq <= DRAW_RANGE * DRAW_RANGE).then_some((*effect, distance_sq))
            })
            .take(MAX_DRAW_EFFECTS)
        {
            draw.effect(effect, distance_sq <= DETAIL_RANGE * DETAIL_RANGE);
        }
        draw.meshes()
    }
}

impl Draw {
    // 固定步长与实际开火相同，虚线只画到地形或水面。
    fn preview(&mut self, mut flight: Flight, drag: f64, land: &impl Terrain) {
        for step in 0..3 * STEP_HZ {
            flight.step(drag);
            let stop = land.medium(flight.at.cell) != Medium::Air;
            if step % 5 == 0 || stop {
                let size = if stop {
                    0.32
                } else {
                    0.065 + step as f32 * 0.00055
                };
                let at = DVec3::from(flight.at.from_origin([0.; 3]));
                self.block(at, Vec3::splat(size), Quat::IDENTITY, self.tiles.guide);
            }
            if stop {
                break;
            }
        }
    }

    fn shot(&mut self, shot: Shot, elapsed: f32) {
        // 传输停顿时不能一直把炮弹画下去。
        if elapsed > 0.8 {
            return;
        }
        let mut flight = Flight {
            at: WorldPoint::new([0; 3], shot.at),
            velocity: shot.velocity,
        };
        let drag = caliber(shot.heavy).spec().drag;
        let ticks = elapsed.min(0.25) * STEP_HZ as f32;
        for _ in 0..ticks as u32 {
            flight.step(drag);
        }
        let velocity = DVec3::from(flight.velocity);
        let at = DVec3::from(flight.at.from_origin([0.; 3]))
            + velocity * f64::from(ticks.fract()) / f64::from(STEP_HZ);
        let dir = velocity.try_normalize().unwrap_or(DVec3::Z);
        let turn = Quat::from_rotation_arc(Vec3::Z, dir.as_vec3());
        let size = if shot.heavy { 0.36 } else { 0.24 };
        self.block(at, Vec3::new(size, size, 2. * size), turn, self.tiles.shell);
        for i in 1..=5 {
            let tail = at - dir * (f64::from(i) * 0.48);
            let w = size * (1. - 0.14 * i as f32);
            self.block(tail, Vec3::new(w, w, 0.45), turn, self.tiles.fire);
        }
    }

    fn effect(&mut self, effect: Effect, near: bool) {
        let dir = effect.dir.try_normalize().unwrap_or(Vec3::Y);
        match effect.kind {
            Kind::Muzzle => self.muzzle(effect, dir, near),
            Kind::Splash => self.splash(effect, near),
            Kind::Hit | Kind::Spark => self.impact(effect, dir, near),
            Kind::Smoke => self.smoke(effect, dir, near, false),
            Kind::Seam => self.seam(effect, dir, near),
            Kind::Leak => self.leak(effect, dir, near),
        }
    }
}

// 8 个离散方向让颗粒的外形偏向体素风格，远处只画一半方向。
const DIAGONAL: f32 = std::f32::consts::FRAC_1_SQRT_2;
const RADIAL: [[f32; 2]; 8] = [
    [1., 0.],
    [DIAGONAL, DIAGONAL],
    [0., 1.],
    [-DIAGONAL, DIAGONAL],
    [-1., 0.],
    [-DIAGONAL, -DIAGONAL],
    [0., -1.],
    [DIAGONAL, -DIAGONAL],
];

fn radial(near: bool) -> impl Iterator<Item = (usize, [f32; 2])> {
    RADIAL
        .into_iter()
        .enumerate()
        .step_by(if near { 1 } else { 2 })
}

fn plane(normal: Vec3) -> (Vec3, Vec3) {
    let right = Vec3::Y.cross(normal).try_normalize().unwrap_or(Vec3::X);
    (right, normal.cross(right))
}

fn scale(effect: Effect) -> f32 {
    0.68 + 0.47 * effect.strength.clamp(0., 1.)
}
