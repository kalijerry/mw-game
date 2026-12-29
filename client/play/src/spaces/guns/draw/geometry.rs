//! 按区块生成可复用体素材质的短寿命盒状特效。

use glam::{DVec3, Quat, Vec3};
use mw_scene::voxel::{vertex, ChunkMesh, ChunkVertex, CHUNK};
use mw_world::Coord;
use std::collections::BTreeMap;

// 角点编号的三个位分别表示 X、Y、Z 正半轴。各面与顶点法线表同序。
const FACES: [[usize; 4]; 6] = [
    [5, 1, 3, 7],
    [0, 4, 6, 2],
    [6, 7, 3, 2],
    [0, 1, 5, 4],
    [4, 5, 7, 6],
    [1, 0, 2, 3],
];
const UV: [[u8; 2]; 4] = [[0, 1], [1, 1], [1, 0], [0, 0]];

#[derive(Clone, Copy)]
pub(super) struct Paint {
    tile: u16,
    block: u8,
    sky: u8,
    flags: u8,
}

impl Paint {
    fn glow(tile: u16) -> Self {
        Self {
            tile,
            block: 255,
            sky: 255,
            flags: vertex::flags::EMISSIVE,
        }
    }

    // 短小颗粒只采样色块中央几像素，不把整张铆钉、包边或波纹缩成一块飞砖。
    fn fleck(mut self) -> Self {
        self.flags |= vertex::flags::FINE_UV;
        self
    }

    fn lit(tile: u16, block: u8, sky: u8) -> Self {
        Self {
            tile,
            block,
            sky,
            flags: 0,
        }
    }
}

pub(super) struct Tiles {
    pub(super) guide: Paint,
    pub(super) shell: Paint,
    pub(super) fire: Paint,
    pub(super) ember: Paint,
    pub(super) core: Paint,
    pub(super) water: Paint,
    pub(super) foam: Paint,
    pub(super) steel: Paint,
    pub(super) slag: Paint,
    pub(super) smoke: Paint,
    pub(super) dust: Paint,
}

pub(super) struct Draw {
    revision: u64,
    chunks: BTreeMap<[Coord; 3], ChunkMesh>,
    pub(super) tiles: Tiles,
}

impl Draw {
    pub(super) fn new(revision: u64, tile: impl Fn(&str) -> u16) -> Self {
        let iron = tile("base:iron_block");
        let snow = tile("base:snow");
        let charcoal = tile("base:deep_stone");
        Self {
            revision,
            chunks: BTreeMap::new(),
            tiles: Tiles {
                guide: Paint::glow(iron),
                shell: Paint::glow(tile("base:gun_barrel")),
                fire: Paint::glow(tile("base:lava")).fleck(),
                ember: Paint::glow(tile("base:copper_block")).fleck(),
                core: Paint::glow(snow).fleck(),
                water: Paint::lit(tile("base:blue_ice"), 155, 240).fleck(),
                foam: Paint::lit(snow, 190, 255).fleck(),
                steel: Paint::lit(iron, 100, 205).fleck(),
                slag: Paint::lit(tile("base:coal_block"), 60, 160).fleck(),
                smoke: Paint::lit(charcoal, 95, 190).fleck(),
                dust: Paint::lit(tile("base:concrete"), 94, 180).fleck(),
            },
        }
    }

    pub(super) fn meshes(self) -> Vec<ChunkMesh> {
        self.chunks.into_values().collect()
    }

    pub(super) fn block(&mut self, at: DVec3, size: Vec3, turn: Quat, paint: Paint) {
        let key = (at / f64::from(CHUNK)).floor().as_i64vec3().to_array();
        let mesh = self.chunks.entry(key).or_insert_with(|| ChunkMesh {
            key,
            revision: self.revision,
            ..Default::default()
        });
        let center = (at - DVec3::from(mesh.origin())).as_vec3();
        let axes = [turn * Vec3::X, turn * Vec3::Y, turn * Vec3::Z];
        let half = [
            axes[0] * (size.x * 0.5),
            axes[1] * (size.y * 0.5),
            axes[2] * (size.z * 0.5),
        ];
        let corners: [Vec3; 8] = std::array::from_fn(|i| {
            let x = if i & 1 == 0 { -half[0] } else { half[0] };
            let y = if i & 2 == 0 { -half[1] } else { half[1] };
            let z = if i & 4 == 0 { -half[2] } else { half[2] };
            center + x + y + z
        });
        let part = &mut mesh.opaque;
        for (face, corners_of_face) in FACES.into_iter().enumerate() {
            let normal = if turn == Quat::IDENTITY {
                face as u8
            } else {
                let axis = axes[face / 2];
                vertex::turned_normal(if face % 2 == 0 { axis } else { -axis })
            };
            let base = part.vertices.len() as u32;
            let fine = paint.flags & vertex::flags::FINE_UV != 0;
            for (corner, [u, v]) in corners_of_face.into_iter().zip(UV) {
                let [u, v] = if fine {
                    [12 + 8 * u, 12 + 8 * v]
                } else {
                    [u, v]
                };
                part.vertices.push(ChunkVertex {
                    pos: corners[corner].to_array(),
                    normal,
                    tile: paint.tile,
                    u,
                    v,
                    block_light: paint.block,
                    sky_light: paint.sky,
                    flags: paint.flags,
                    ao: 0,
                });
            }
            part.indices
                .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
        }
    }

    /// 细长的盒子沿运动方向摆放，给火花和水滴留一段清楚的轮廓。
    pub(super) fn streak(&mut self, at: DVec3, dir: Vec3, width: f32, length: f32, paint: Paint) {
        let ahead = dir.try_normalize().unwrap_or(Vec3::Z);
        let turn = Quat::from_rotation_arc(Vec3::Z, ahead);
        self.block(at, Vec3::new(width, width, length), turn, paint);
    }
}
