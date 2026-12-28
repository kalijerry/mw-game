//! 舰炮轨迹。瞄准时的虚线只画到地形或水面，飞弹和落点必须来自服务端。

use super::caliber;
use crate::VoxelGame;
use glam::{DVec3, Quat, Vec3};
use mw_gun_deck::{Land, Shot, Strike};
use mw_gunnery::{Flight, Medium, Terrain, WorldPoint, STEP_HZ};
use mw_scene::voxel::{held, vertex, ChunkMesh, ChunkVertex, CHUNK};
use mw_world::Coord;
use std::collections::BTreeMap;

/// 溅水和命中标记显示的秒数。
pub(super) const DURATION: f32 = 0.85;

impl VoxelGame {
    pub(in crate::spaces) fn gun_meshes(&self, revision: u64) -> Vec<ChunkMesh> {
        let guns = &self.dim.spaces.guns;
        if guns.station.is_none() && guns.frame.shells.is_empty() && guns.marks.is_empty() {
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
        let mut draw = Draw {
            revision,
            chunks: BTreeMap::new(),
            cube: held::cube(),
            guide: tile("base:iron_block"),
            splash: tile("base:blue_ice"),
            fire: tile("base:lava"),
            shell: tile("base:gun_barrel"),
        };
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
        for &(strike, age) in &guns.marks {
            draw.strike(strike, age / DURATION);
        }
        draw.chunks.into_values().collect()
    }
}

struct Draw {
    revision: u64,
    chunks: BTreeMap<[Coord; 3], ChunkMesh>,
    cube: Vec<held::Quad>,
    guide: u16,
    splash: u16,
    fire: u16,
    shell: u16,
}

impl Draw {
    // 固定步长与实际开火相同。每隔三格左右留一个亮点，点的大小随距离略微增加。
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
                self.block(at, Vec3::splat(size), Quat::IDENTITY, self.guide);
            }
            if stop {
                break;
            }
        }
    }

    fn shot(&mut self, shot: Shot, elapsed: f32) {
        // 短暂外推两份快照之间的位置；传输停顿时不能一直把炮弹画下去。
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
        self.block(at, Vec3::new(size, size, 2. * size), turn, self.shell);
        for i in 1..=5 {
            let tail = at - dir * (f64::from(i) * 0.48);
            let w = size * (1. - 0.14 * i as f32);
            self.block(tail, Vec3::new(w, w, 0.45), turn, self.fire);
        }
    }

    fn strike(&mut self, strike: Strike, t: f32) {
        let water = strike.kind == 0;
        let center = DVec3::from(strike.at);
        let radius = f64::from(t) * if water { 1.8 } else { 2.6 };
        // 近水面的白沫和蓝色水柱；地面、船体用更低的橙色散点。
        for i in 0..16 {
            let angle = f64::from(i) * std::f64::consts::TAU / 16.;
            let (x, z) = angle.sin_cos();
            let outward = DVec3::new(x, 0., z);
            let high = if water { 2.6 } else { 1.2 };
            let y = high * 4. * t * (1. - t) * (1. - (i % 3) as f32 * 0.2);
            let at = center + outward * radius + DVec3::Y * f64::from(y);
            let tile = match (water, i % 2) {
                (true, 0) => self.splash,
                (true, _) => self.guide,
                (false, _) => self.fire,
            };
            let size = Vec3::new(0.27, if water { 0.66 } else { 0.3 }, 0.27) * (1. - t);
            self.block(at, size, Quat::IDENTITY, tile);
        }
    }

    fn block(&mut self, at: DVec3, size: Vec3, turn: Quat, tile: u16) {
        let key = (at / f64::from(CHUNK)).floor().as_i64vec3().to_array();
        let mesh = self.chunks.entry(key).or_insert_with(|| ChunkMesh {
            key,
            revision: self.revision,
            ..Default::default()
        });
        let center = (at - DVec3::from(mesh.origin())).as_vec3();
        let part = &mut mesh.opaque;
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
                    block_light: 255,
                    sky_light: 255,
                    flags: vertex::flags::EMISSIVE,
                    ao: 0,
                });
            }
            part.indices
                .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
        }
    }
}
