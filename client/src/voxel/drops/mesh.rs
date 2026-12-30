//! 按 [`DropPose`] 生成带平滑球面法线与堆叠微偏角的掉落物网格。
//!
//! 保留旧 [`super::drop_meshes`] 兼容，新路径统一使用 [`Affine3A::from_scale_rotation_translation`]
//! 与 [`turned_normal`]（编码 `8..=247`），支持居中归一化的立体像素 [`held::Quad`] 轮廓、
//! 缺图薄盒回退及基于 `seed` 的确定性多件堆叠微偏角。

use super::{gear, DropPose, DropShape, CUBE_SIZE, FACES, SPRITE_SIZE, SPRITE_THICKNESS, STACK};
use crate::voxel::held;
use crate::voxel::mesh::{ChunkMesh, MeshPart};
use crate::voxel::vertex::{turned_normal, ChunkVertex};
use crate::voxel::CHUNK;
use glam::{Affine3A, EulerRot, Quat, Vec3};
use std::collections::BTreeMap;

/// 堆叠副件绕 Y 轴的最大确定性微偏角（弧度）。
const STACK_YAW_RAD: f32 = 0.18;
/// 堆叠副件俯仰与横滚的最大确定性微倾角（弧度）。
const STACK_TILT_RAD: f32 = 0.06;
/// 拾取缩淡接近零时跳过几何生成的缩放下限。
const MIN_SCALE: f32 = 1e-4;
/// 立体器具在地面上的基础缩放（与 [`gear::push_lying`] 对齐）。
const GEAR_SCALE: f32 = 0.75;

/// 按 [`DropPose`] 列表构建分块掉落物网格。
///
/// `sprite_outline(item_id)` 为 [`DropShape::Sprite`] 提供居中归一化的立体像素挤出网格；
/// 返回 `None` 或空切片时回退为同样使用平滑法线与 3D 姿态的薄盒。
pub fn drop_pose_meshes<'a>(
    poses: &[DropPose],
    revision: u64,
    sprite_outline: impl Fn(u32) -> Option<&'a [held::Quad]>,
) -> Vec<ChunkMesh> {
    let mut by_chunk: BTreeMap<[i64; 3], ChunkMesh> = BTreeMap::new();
    for pose in poses {
        if pose.scale.iter().any(|&s| !s.is_finite() || s <= MIN_SCALE) {
            continue;
        }
        let key = pose.pos.map(|v| (v / f64::from(CHUNK)).floor() as i64);
        let at: [f32; 3] =
            std::array::from_fn(|i| (pose.pos[i] - (key[i] * i64::from(CHUNK)) as f64) as f32);
        let mesh = by_chunk.entry(key).or_insert_with(|| ChunkMesh {
            key,
            revision,
            ..ChunkMesh::default()
        });
        let scale = Vec3::from(pose.scale);
        let base_rot = if pose.rot.is_finite() && pose.rot.length_squared() > 1e-8 {
            pose.rot.normalize()
        } else {
            Quat::IDENTITY
        };
        let light = [pose.block_light, pose.sky_light];
        let copies = usize::from(pose.copies.clamp(1, 5));
        for (idx, off) in STACK.iter().take(copies).enumerate() {
            let foot = [
                at[0] + off[0] * scale.x,
                at[1] + pose.lift + off[1] * scale.y,
                at[2] + off[2] * scale.z,
            ];
            let rot = (base_rot * copy_jitter(pose.seed, idx)).normalize();
            match pose.shape {
                DropShape::Gear { kind, tiles } => {
                    let quads = held::gear(kind, 0.0).quads;
                    gear::push_lying_pose(
                        &mut mesh.opaque,
                        foot,
                        rot,
                        scale,
                        GEAR_SCALE,
                        &quads,
                        &tiles,
                        light,
                    );
                }
                DropShape::Cube { tiles } => {
                    let half = [CUBE_SIZE * 0.5; 3];
                    let centre = [foot[0], foot[1] + half[1] * scale.y, foot[2]];
                    push_box_posed(&mut mesh.opaque, centre, half, rot, scale, tiles, light);
                }
                DropShape::Sprite { tile } => {
                    if let Some(quads) = sprite_outline(pose.item_id).filter(|q| !q.is_empty()) {
                        gear::push_lying_pose(
                            &mut mesh.opaque,
                            foot,
                            rot,
                            scale,
                            1.0,
                            quads,
                            &[tile],
                            light,
                        );
                    } else {
                        let half = [SPRITE_SIZE * 0.5, SPRITE_SIZE * 0.5, SPRITE_THICKNESS * 0.5];
                        let centre = [foot[0], foot[1] + half[1] * scale.y, foot[2]];
                        push_box_posed(
                            &mut mesh.opaque,
                            centre,
                            half,
                            rot,
                            scale,
                            [tile; 6],
                            light,
                        );
                    }
                }
            }
        }
    }
    by_chunk.into_values().collect()
}

/// 基于 `seed` 与副本序号生成确定性微偏角，消除多件堆叠时的共面闪烁。
fn copy_jitter(seed: u64, copy_index: usize) -> Quat {
    if copy_index == 0 {
        return Quat::IDENTITY;
    }
    let mut x = seed ^ (copy_index as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^= x >> 31;
    let unit = |shift: u32| (((x >> shift) & 0xffff) as f32 / 65535.0) * 2.0 - 1.0;
    Quat::from_euler(
        EulerRot::YXZ,
        unit(0) * STACK_YAW_RAD,
        unit(16) * STACK_TILT_RAD,
        unit(32) * STACK_TILT_RAD,
    )
}

/// 向网格写入按任意 3D 四元数与各轴缩放变换的盒子，法线统一使用 [`turned_normal`]。
fn push_box_posed(
    part: &mut MeshPart,
    centre: [f32; 3],
    half: [f32; 3],
    rot: Quat,
    scale: Vec3,
    tiles: [u16; 6],
    light: [u8; 2],
) {
    const UV: [[u8; 2]; 4] = [[0, 1], [1, 1], [1, 0], [0, 0]];
    let at = Affine3A::from_scale_rotation_translation(scale, rot, Vec3::from(centre));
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
    for (face, (n, r, u)) in FACES.iter().enumerate() {
        let extent = |axis: &[f32; 3]| axis.iter().zip(half).map(|(a, h)| a.abs() * h).sum::<f32>();
        let (depth, er, eu) = (extent(n), extent(r), extent(u));
        let normal = turned_normal(rot * (Vec3::from(*n) * inv_scale));
        let base = part.vertices.len() as u32;
        for (k, (sr, su)) in [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)]
            .into_iter()
            .enumerate()
        {
            let local = Vec3::from(std::array::from_fn(|i| {
                n[i] * depth + r[i] * sr * er + u[i] * su * eu
            }));
            part.vertices.push(ChunkVertex {
                pos: at.transform_point3(local).to_array(),
                normal,
                u: UV[k][0],
                v: UV[k][1],
                tile: tiles[face],
                block_light: light[0],
                sky_light: light[1],
                ao: 0,
                flags: 0,
            });
        }
        part.indices
            .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    }
}
