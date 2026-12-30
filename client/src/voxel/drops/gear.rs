//! 立体器具的面写进区块网格：拿在别人手里和掉在地上共用。

use crate::voxel::held::Quad;
use crate::voxel::mesh::MeshPart;
use crate::voxel::vertex::{flags, turned_normal, ChunkVertex, FINE_UV_STEPS};
use glam::{Affine3A, Quat, Vec3};

/// 把手坐标系的面经 `at` 摆进网格；`image` 超出 `tiles` 时取最后一张。
pub(in crate::voxel) fn push_quads(
    out: &mut MeshPart,
    at: Affine3A,
    quads: &[Quad],
    tiles: &[u16],
    light: [u8; 2],
) {
    push_quads_normal(out, at, None, quads, tiles, light);
}

fn push_quads_normal(
    out: &mut MeshPart,
    at: Affine3A,
    normal_rot: Option<(Quat, Vec3)>,
    quads: &[Quad],
    tiles: &[u16],
    light: [u8; 2],
) {
    if quads.is_empty() || tiles.is_empty() {
        return;
    }
    for q in quads {
        let dir = match normal_rot {
            Some((rot, inv_scale)) => rot * (Vec3::from(q.normal) * inv_scale),
            None => at.transform_vector3(Vec3::from(q.normal)),
        };
        let normal = turned_normal(dir);
        let tile = tiles[usize::from(q.image).min(tiles.len() - 1)];
        let base = out.vertices.len() as u32;
        for (pos, uv) in q.pos.iter().zip(q.uv) {
            let [u, v] = uv.map(|t| (t * FINE_UV_STEPS).round() as u8);
            out.vertices.push(ChunkVertex {
                pos: at.transform_point3(Vec3::from(*pos)).to_array(),
                normal,
                u,
                v,
                tile,
                block_light: light[0],
                sky_light: light[1],
                ao: 0,
                flags: flags::FINE_UV,
            });
        }
        out.indices
            .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    }
}

/// 掉在地上的一件：按自身包围盒居中，最低处落在 `foot`，绕竖轴转 `yaw`。
pub(super) fn push_lying(
    out: &mut MeshPart,
    foot: [f32; 3],
    yaw: f32,
    quads: &[Quad],
    tiles: [u16; 5],
    light: [u8; 2],
) {
    /// 比拿在手里小一点，和图标薄片差不多大。
    const SCALE: f32 = 0.75;
    push_lying_pose(
        out,
        foot,
        Quat::from_rotation_y(yaw),
        Vec3::ONE,
        SCALE,
        quads,
        &tiles,
        light,
    );
}

/// 掉在地上的一件，支持任意 3D 四元数旋转与各轴缩放；按包围盒中心旋转并保持底面贴合 `foot`。
#[allow(clippy::too_many_arguments)]
pub(super) fn push_lying_pose(
    out: &mut MeshPart,
    foot: [f32; 3],
    rot: Quat,
    scale: Vec3,
    base_scale: f32,
    quads: &[Quad],
    tiles: &[u16],
    light: [u8; 2],
) {
    if quads.is_empty() || tiles.is_empty() {
        return;
    }
    let points = quads.iter().flat_map(|q| q.pos).map(Vec3::from);
    let (lo, hi) = points.fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(p), b.max(p)));
    let mid = (lo + hi) * 0.5;
    let half_h = (hi.y - lo.y) * 0.5 * base_scale;
    let centre = Vec3::from(foot) + Vec3::Y * (half_h * scale.y);
    let at = Affine3A::from_scale_rotation_translation(scale * base_scale, rot, centre)
        * Affine3A::from_translation(-mid);
    let inv_scale = Vec3::new(
        if scale.x.abs() > 1e-6 {
            1.0 / scale.x
        } else {
            1.0
        },
        if scale.y.abs() > 1e-6 {
            1.0 / scale.y
        } else {
            1.0
        },
        if scale.z.abs() > 1e-6 {
            1.0 / scale.z
        } else {
            1.0
        },
    );
    push_quads_normal(out, at, Some((rot, inv_scale)), quads, tiles, light);
}
