//! 将静态区块与动态生物网格提交给 `motion_gt` 光栅器。

use super::triangle::{draw_triangle, vertex_uv, Target, Vertex};
use super::{displaced, CHUNK_BLOCKS, LEAP_DISTANCE};
use glam::{DMat4, DVec3, Vec3};
use mw_scene::voxel::{
    vertex::{self, ChunkVertex},
    ChunkMesh, MeshPart,
};

pub(super) struct Matrices {
    pub now_rel: DMat4,
    pub was_rel: DMat4,
    pub now_eye: DVec3,
    pub was_eye: DVec3,
}

fn make_vertex(m: &Matrices, p_now: DVec3, p_was: DVec3, v: &ChunkVertex) -> Vertex {
    Vertex {
        now_clip: m.now_rel * (p_now - m.now_eye).extend(1.0),
        was_clip: m.was_rel * (p_was - m.was_eye).extend(1.0),
        uv: vertex_uv(v),
        tile: v.tile,
    }
}

pub(super) fn draw_static(
    target: &mut Target<'_>,
    mats: &Matrices,
    part: &MeshPart,
    origin: DVec3,
    (t_now, t_was): (f32, f32),
    alpha_min: u8,
    skip_liquid: bool,
) {
    if !part.is_valid() || part.is_empty() {
        return;
    }
    for tri in part.indices.chunks_exact(3) {
        let [v0, v1, v2] = [
            &part.vertices[tri[0] as usize],
            &part.vertices[tri[1] as usize],
            &part.vertices[tri[2] as usize],
        ];
        if skip_liquid && ((v0.flags | v1.flags | v2.flags) & vertex::flags::LIQUID != 0) {
            continue;
        }
        let make = |v: &ChunkVertex| {
            let world = origin + Vec3::from_array(v.pos).as_dvec3();
            let wrapped = Vec3::new(
                world.x.rem_euclid(4096.0) as f32,
                world.y as f32,
                world.z.rem_euclid(4096.0) as f32,
            );
            let sway = |t: f32| {
                if v.flags & vertex::flags::SWAY != 0 {
                    (displaced(wrapped, v.flags, t) - wrapped).as_dvec3()
                } else {
                    DVec3::ZERO
                }
            };
            make_vertex(mats, world + sway(t_now), world + sway(t_was), v)
        };
        draw_triangle(target, [make(v0), make(v1), make(v2)], alpha_min);
    }
}

fn flatten_dynamic(meshes: &[ChunkMesh]) -> (Vec<(DVec3, ChunkVertex)>, Vec<u32>) {
    let mut verts = Vec::new();
    let mut indices = Vec::new();
    let mut base = 0u32;
    for m in meshes {
        let part = &m.opaque;
        if !part.is_valid() || part.is_empty() {
            continue;
        }
        let origin = DVec3::new(
            m.key[0] as f64 * CHUNK_BLOCKS,
            m.key[1] as f64 * CHUNK_BLOCKS,
            m.key[2] as f64 * CHUNK_BLOCKS,
        );
        for v in &part.vertices {
            verts.push((origin + Vec3::from_array(v.pos).as_dvec3(), *v));
        }
        indices.extend(part.indices.iter().map(|i| i + base));
        base += part.vertices.len() as u32;
    }
    (verts, indices)
}

pub(super) fn draw_dynamic(
    target: &mut Target<'_>,
    mats: &Matrices,
    now_meshes: &[ChunkMesh],
    was_meshes: &[ChunkMesh],
    alpha_min: u8,
) {
    let (now_v, now_i) = flatten_dynamic(now_meshes);
    if now_i.is_empty() {
        return;
    }
    let (was_v, was_i) = flatten_dynamic(was_meshes);
    let paired = now_v.len() == was_v.len() && now_i.len() == was_i.len();
    for tri in now_i.chunks_exact(3) {
        let make = |idx: u32| {
            let (p_now, v) = now_v[idx as usize];
            let p_was = if paired {
                let candidate = was_v[idx as usize].0;
                if (p_now - candidate).length() > LEAP_DISTANCE {
                    p_now
                } else {
                    candidate
                }
            } else {
                p_now
            };
            make_vertex(mats, p_now, p_was, &v)
        };
        draw_triangle(
            target,
            [make(tri[0]), make(tri[1]), make(tri[2])],
            alpha_min,
        );
    }
}
