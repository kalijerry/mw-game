//! 海战爆发与进水的纯体素动态网格绘制：炮口火光与烟、装甲火花/焦烟/断缝爆裂、
//! 船体碎片、水柱与白沫环、舱室涌水指示。全部使用自有基础贴图，零第三方素材。

use super::{Burst, NavalFxKind};
use glam::{DVec3, Quat, Vec3};
use mw_scene::voxel::{held, vertex, ChunkMesh, ChunkVertex, CHUNK};
use mw_world::Coord;
use std::collections::BTreeMap;
use std::f32::consts::TAU;

pub(super) struct Tiles {
    pub(super) fire: u16,
    pub(super) foam: u16,
    pub(super) water: u16,
    pub(super) smoke: u16,
    pub(super) scorch: u16,
    pub(super) steel: u16,
    pub(super) wood: u16,
}

pub(super) struct Draw {
    pub(super) revision: u64,
    pub(super) chunks: BTreeMap<[Coord; 3], ChunkMesh>,
    pub(super) cube: Vec<held::Quad>,
    pub(super) t: Tiles,
}

pub(super) fn hash_unit(seed: u64, idx: u64) -> f32 {
    let mut z = seed
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add(idx.wrapping_mul(0xBF58_476D_1CE4_E5B9));
    z = (z ^ (z >> 30)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z & 0xFFFF) as f32 / 65_535.0
}

fn basis(dir: Vec3) -> (Vec3, Vec3, Vec3) {
    let fwd = dir.try_normalize().unwrap_or(Vec3::Y);
    let hint = if fwd.y.abs() > 0.9 { Vec3::X } else { Vec3::Y };
    let right = fwd.cross(hint).normalize_or(Vec3::X);
    let up = right.cross(fwd).normalize_or(Vec3::Y);
    (fwd, right, up)
}

impl Draw {
    pub(super) fn block(&mut self, at: DVec3, size: Vec3, turn: Quat, tile: u16, emissive: bool) {
        if size.x <= 0.01 || size.y <= 0.01 || size.z <= 0.01 || !at.is_finite() {
            return;
        }
        let key = (at / f64::from(CHUNK)).floor().as_i64vec3().to_array();
        let mesh = self.chunks.entry(key).or_insert_with(|| ChunkMesh {
            key,
            revision: self.revision,
            ..Default::default()
        });
        let center = (at - DVec3::from(mesh.origin())).as_vec3();
        let part = &mut mesh.opaque;
        let flags = if emissive { vertex::flags::EMISSIVE } else { 0 };
        for face in &self.cube {
            let normal = vertex::turned_normal(turn * Vec3::from(face.normal));
            let base = part.vertices.len() as u32;
            for (p, [u, v]) in face.pos.into_iter().zip(face.uv) {
                let local = Vec3::from(p) / held::CUBE_SIZE - Vec3::Y * 0.5;
                part.vertices.push(ChunkVertex {
                    pos: (center + turn * (local * size)).to_array(),
                    normal,
                    tile,
                    u: u as u8,
                    v: v as u8,
                    block_light: if emissive { 255 } else { 180 },
                    sky_light: 255,
                    flags,
                    ao: 0,
                });
            }
            part.indices
                .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
        }
    }

    pub(super) fn burst(&mut self, b: &Burst) {
        let u = (b.age / b.duration).clamp(0.0, 1.0);
        match b.kind {
            NavalFxKind::MuzzleLight | NavalFxKind::MuzzleHeavy => self.muzzle(b, u),
            NavalFxKind::ArmorSpark => self.armor_spark(b, u),
            NavalFxKind::ArmorSmoke => self.smoke_plume(b, u, if b.heavy { 1.35 } else { 1.0 }),
            NavalFxKind::SeamBurst => {
                self.armor_spark(b, (u * 1.4).min(1.0));
                self.debris(b, u, self.t.steel, 14, 1.35);
                self.smoke_plume(b, u, 1.25);
            }
            NavalFxKind::HullHit => {
                self.armor_spark(b, (u * 1.5).min(1.0));
                self.debris(
                    b,
                    u,
                    if b.heavy { self.t.steel } else { self.t.wood },
                    12,
                    1.15,
                );
                self.smoke_plume(b, u, if b.heavy { 1.25 } else { 0.85 });
            }
            NavalFxKind::GroundHit => {
                self.debris(b, u, self.t.smoke, 12, 1.0);
                self.smoke_plume(b, u, if b.heavy { 1.15 } else { 0.8 });
            }
            NavalFxKind::WaterColumn => self.water_column(b, u),
            NavalFxKind::FloodRush => self.flood_rush(b, u),
            NavalFxKind::FloodLap => {}
        }
    }

    fn muzzle(&mut self, b: &Burst, u: f32) {
        let scale = if b.heavy { 1.55 } else { 1.0 };
        let origin = DVec3::from(b.at);
        let (fwd, right, up) = basis(Vec3::from_array(b.dir));
        // 前 0.22 秒的炽白炮口火光与外焰。
        let flash_t = b.age / (0.22 * scale);
        if flash_t < 1.0 {
            let fade = 1.0 - flash_t;
            let turn = Quat::from_rotation_arc(Vec3::Z, fwd);
            self.block(
                origin + fwd.as_dvec3() * (0.45 * scale as f64),
                Vec3::new(0.55, 0.55, 1.15) * scale * fade,
                turn,
                self.t.foam,
                true,
            );
            self.block(
                origin + fwd.as_dvec3() * (1.25 * scale as f64),
                Vec3::new(0.75, 0.75, 1.65) * scale * fade,
                turn,
                self.t.fire,
                true,
            );
            for i in 0..6u64 {
                let ang = (i as f32 / 6.0) * TAU;
                let side = right * ang.cos() + up * ang.sin();
                let dist = (0.35 + flash_t * 1.45) * scale;
                let pos = origin + (fwd * (dist * 1.1) + side * (dist * 0.45)).as_dvec3();
                self.block(
                    pos,
                    Vec3::splat(0.24 * scale * fade),
                    Quat::IDENTITY,
                    self.t.fire,
                    true,
                );
            }
        }
        // 向前冲出再缓慢上浮的炮烟团。
        let count = if b.heavy { 10u64 } else { 7u64 };
        for i in 0..count {
            let jitter_a = hash_unit(b.seed, i * 3) * TAU;
            let spread = (0.35 + hash_unit(b.seed, i * 3 + 1) * 1.15) * scale;
            let reach = (0.6 + i as f32 * 0.42 + u * 2.2) * scale;
            let rise = u * u * (1.8 + hash_unit(b.seed, i * 3 + 2) * 1.4) * scale;
            let drift = fwd * reach * (1.0 - 0.35 * u)
                + (right * jitter_a.cos() + up * jitter_a.sin()) * spread * (0.4 + u)
                + Vec3::Y * rise;
            let sz = (0.38 + u * 0.72) * (1.0 - u * 0.78) * scale;
            let tile = if i % 3 == 0 {
                self.t.foam
            } else {
                self.t.smoke
            };
            self.block(
                origin + drift.as_dvec3(),
                Vec3::new(sz * 1.15, sz * 0.85, sz * 1.15),
                Quat::from_rotation_y(u * 1.2 + i as f32),
                tile,
                false,
            );
        }
    }

    fn armor_spark(&mut self, b: &Burst, u: f32) {
        let origin = DVec3::from(b.at);
        let (fwd, right, up) = basis(Vec3::from_array(b.dir));
        let scale = (0.75 + 0.55 * b.intensity) * if b.heavy { 1.35 } else { 1.0 };
        if u < 0.25 {
            let core = (1.0 - u / 0.25) * 0.65 * scale;
            self.block(
                origin + fwd.as_dvec3() * 0.18,
                Vec3::splat(core),
                Quat::IDENTITY,
                self.t.foam,
                true,
            );
        }
        let count = if b.heavy { 16u64 } else { 11u64 };
        let t = b.age;
        for i in 0..count {
            let phi = hash_unit(b.seed, i * 5) * TAU;
            let cone = 0.25 + hash_unit(b.seed, i * 5 + 1) * 0.95;
            let speed = (4.0 + hash_unit(b.seed, i * 5 + 2) * 7.5) * scale;
            let vel = (fwd + (right * phi.cos() + up * phi.sin()) * cone).normalize_or(fwd) * speed;
            let pos = origin + (vel * t + Vec3::NEG_Y * (4.9 * t * t)).as_dvec3();
            let turn = Quat::from_rotation_arc(Vec3::Z, vel.normalize_or(Vec3::Y));
            let s = (1.0 - u) * 0.16 * scale;
            let tile = if i % 4 == 0 { self.t.foam } else { self.t.fire };
            self.block(pos, Vec3::new(s, s, s * 3.2), turn, tile, true);
        }
    }

    fn debris(&mut self, b: &Burst, u: f32, tile: u16, count: u64, boost: f32) {
        let origin = DVec3::from(b.at);
        let (fwd, right, up) = basis(Vec3::from_array(b.dir));
        let t = b.age;
        let scale = (0.8 + 0.45 * b.intensity) * boost;
        for i in 0..count {
            let phi = hash_unit(b.seed + 71, i * 4) * TAU;
            let spread = 0.4 + hash_unit(b.seed + 71, i * 4 + 1) * 1.1;
            let speed = (2.6 + hash_unit(b.seed + 71, i * 4 + 2) * 5.2) * scale;
            let vel = (fwd * 0.8 + Vec3::Y * 0.45 + (right * phi.cos() + up * phi.sin()) * spread)
                .normalize_or(Vec3::Y)
                * speed;
            let pos = origin + (vel * t + Vec3::NEG_Y * (5.8 * t * t)).as_dvec3();
            let spin = Quat::from_euler(
                glam::EulerRot::XYZ,
                t * 5.0 + i as f32,
                t * 4.2,
                i as f32 * 0.7,
            );
            let sz = (0.14 + hash_unit(b.seed + 71, i * 4 + 3) * 0.14) * (1.0 - u * 0.65) * scale;
            let chip = if i % 3 == 0 { self.t.scorch } else { tile };
            self.block(pos, Vec3::new(sz * 1.4, sz * 0.65, sz), spin, chip, false);
        }
    }

    fn smoke_plume(&mut self, b: &Burst, u: f32, scale: f32) {
        let origin = DVec3::from(b.at);
        let count = 9u64;
        for i in 0..count {
            let phi = hash_unit(b.seed + 131, i * 3) * TAU;
            let spread = 0.4 + i as f32 * 0.14;
            let rad = (0.28 + u * 1.45)
                * scale
                * spread
                * (0.65 + 0.55 * hash_unit(b.seed + 131, i * 3 + 1));
            let rise = (0.25 + i as f32 * 0.28 + u * 2.55) * scale;
            let pos = origin
                + DVec3::new(
                    (phi.cos() * rad) as f64,
                    rise as f64,
                    (phi.sin() * rad) as f64,
                );
            let sz = (0.34 + u * 0.62)
                * (1.0 - u * 0.8)
                * scale
                * (0.78 + 0.36 * hash_unit(b.seed + 131, i * 3 + 2));
            let tile = if i % 2 == 0 {
                self.t.scorch
            } else {
                self.t.smoke
            };
            self.block(
                pos,
                Vec3::new(sz * 1.15, sz * 0.88, sz * 1.15),
                Quat::from_rotation_y(u + i as f32),
                tile,
                false,
            );
        }
    }
}
