//! 训练场断面只改变绘制用的角点和法线，碰撞仍使用原来的盒。
use glam::{DVec3, Quat, Vec3};
use mw_scene::voxel::vertex::{turned_normal, ChunkVertex};
use mw_scene::voxel::ChunkMesh;
use std::sync::OnceLock;

/// 每面的外法线、向右、向上。
const FACES: [[Vec3; 3]; 6] = [
    [Vec3::X, Vec3::NEG_Z, Vec3::Y],
    [Vec3::NEG_X, Vec3::Z, Vec3::Y],
    [Vec3::Y, Vec3::X, Vec3::NEG_Z],
    [Vec3::NEG_Y, Vec3::X, Vec3::Z],
    [Vec3::Z, Vec3::X, Vec3::Y],
    [Vec3::NEG_Z, Vec3::NEG_X, Vec3::Y],
];
const CORNERS: [(f32, f32, [u8; 2]); 4] = [
    (-1., -1., [0, 1]),
    (1., -1., [1, 1]),
    (1., 1., [1, 0]),
    (-1., 1., [0, 0]),
];

/// 只存在于一次网格收集内。按出生顺序分配，清场无需另外回收编号。
pub struct Budget {
    eye: Vec3,
    left: usize,
}

impl Budget {
    pub fn new(eye: DVec3) -> Self {
        static ENABLED: OnceLock<bool> = OnceLock::new();
        let enabled =
            *ENABLED.get_or_init(|| enabled_for(std::env::var("MW_DEBRIS_CUT").ok().as_deref()));
        Self::with_switch(eye, enabled)
    }

    pub fn with_switch(eye: DVec3, enabled: bool) -> Self {
        Self {
            eye: eye.as_vec3(),
            left: if enabled { 32 } else { 0 },
        }
    }

    pub fn shape(&mut self, id: u32, at: Vec3) -> Shape {
        if self.left == 0 || at.distance_squared(self.eye) > 16. * 16. {
            return Shape(Vec3::ZERO);
        }
        self.left -= 1;
        let axis = [Vec3::X, Vec3::Z, Vec3::NEG_X, Vec3::NEG_Z];
        Shape(axis[id as usize % axis.len()] * 0.55)
    }
}

pub fn enabled_for(value: Option<&str>) -> bool {
    value == Some("1")
}

pub struct Shape(Vec3);

impl Shape {
    pub fn draw(
        self,
        mesh: &mut ChunkMesh,
        at: Vec3,
        half: f32,
        (block, sky): (u8, u8),
        turn: Quat,
        tiles: [u16; 6],
    ) {
        let part = &mut mesh.opaque;
        for ([out, right, up], tile) in FACES.into_iter().zip(tiles) {
            let slope = if out == Vec3::Y { self.0 } else { Vec3::ZERO };
            let normal = turned_normal(turn * (out + slope));
            let first = part.vertices.len() as u32;
            for (x, y, [u, v]) in CORNERS {
                let mut corner = out + right * x + up * y;
                // 相邻面共用同一个切平面，侧面上沿随顶面一起收短。
                if corner.y > 0. && self.0 != Vec3::ZERO {
                    corner.y = 0.45 - self.0.dot(corner);
                }
                let p = at + turn * (corner * half);
                part.vertices.push(ChunkVertex {
                    pos: p.to_array(),
                    normal,
                    u,
                    v,
                    tile,
                    block_light: block * 17,
                    sky_light: sky * 17,
                    ao: 0,
                    flags: 0,
                });
            }
            part.indices.extend([0, 1, 2, 0, 2, 3].map(|k| first + k));
        }
    }
}

#[cfg(test)]
mod tests;
