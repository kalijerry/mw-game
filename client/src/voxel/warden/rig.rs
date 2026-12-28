//! 搭部件的工具：坐标系一层套一层，盒子按实际大小取贴图，像素大小处处一致。

use crate::voxel::drops::FACES;
use crate::voxel::mesh::MeshPart;
use crate::voxel::vertex::{flags, turned_normal, ChunkVertex, FINE_UV_STEPS};
use glam::{Affine3A, EulerRot, Quat, Vec3};
use std::f32::consts::PI;

/// 模型单位换成格；40 单位一格，也正好铺一张贴图。
const UNIT: f32 = 1. / 40.;
/// 整只放大的倍数：首领要比玩家高出一大截。
const SIZE: f32 = 1.35;

/// 贴图位。
#[derive(Clone, Copy)]
pub(super) enum Tile {
    Plate,
    Body,
    Gold,
    Deep,
    Blade,
    /// 发光。
    Core,
}

pub(super) struct Rig<'a> {
    out: &'a mut MeshPart,
    root: Affine3A,
    tiles: [u16; 6],
    light: [u8; 2],
}

/// 子坐标系：在 `parent` 的 `pivot` 处按 俯仰、偏转、侧滚（弧度）转。
pub(super) fn joint(parent: Affine3A, pivot: [f32; 3], turn: [f32; 3]) -> Affine3A {
    let q = Quat::from_euler(EulerRot::YXZ, turn[1], turn[0], turn[2]);
    parent * Affine3A::from_rotation_translation(q, Vec3::from(pivot) * UNIT)
}

impl<'a> Rig<'a> {
    pub(super) fn new(
        out: &'a mut MeshPart,
        feet: [f32; 3],
        yaw: f32,
        tiles: [u16; 6],
        light: [u8; 2],
    ) -> Self {
        let turn = Quat::from_rotation_y(yaw + PI);
        let root = Affine3A::from_scale_rotation_translation(Vec3::splat(SIZE), turn, feet.into());
        Self {
            out,
            root,
            tiles,
            light,
        }
    }

    /// 根坐标系：脚底在原点。
    pub(super) fn root(&self) -> Affine3A {
        self.root
    }

    /// 在坐标系 `at` 里放一个中心在 `centre`、尺寸 `size` 的盒子。每边至多 40 单位铺一张贴图。
    pub(super) fn cube(&mut self, at: Affine3A, centre: [f32; 3], size: [f32; 3], tile: Tile) {
        let at = at * Affine3A::from_translation(Vec3::from(centre) * UNIT);
        let half = Vec3::from(size) * UNIT / 2.;
        let glow = matches!(tile, Tile::Core);
        let face_flags = flags::FINE_UV | if glow { flags::EMISSIVE } else { 0 };
        for (n, r, u) in FACES {
            let (n, r, u) = (Vec3::from(n), Vec3::from(r), Vec3::from(u));
            let span = |axis: Vec3| {
                let cells = (axis.abs().dot(half) * 2.).min(1.);
                (cells * FINE_UV_STEPS).round().max(1.) as u8
            };
            let (w, h) = (span(r), span(u));
            let normal = turned_normal(at.transform_vector3(n).normalize());
            let base = self.out.vertices.len() as u32;
            for (sr, su, tu, tv) in [
                (-1., -1., 0, h),
                (1., -1., w, h),
                (1., 1., w, 0),
                (-1., 1., 0, 0),
            ] {
                self.out.vertices.push(ChunkVertex {
                    pos: at.transform_point3((n + r * sr + u * su) * half).to_array(),
                    normal,
                    u: tu,
                    v: tv,
                    tile: self.tiles[tile as usize],
                    block_light: if glow { 255 } else { self.light[0] },
                    sky_light: self.light[1],
                    ao: 0,
                    flags: face_flags,
                });
            }
            self.out
                .indices
                .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
        }
    }
}
