//! Sub-face vertex emission and numeric sanitization helpers for `armor_deform`.

use super::{encode_fine_uv, quantize_sloped_normal, ArmorDeformConfig, ArmorFaceDeform};
use crate::voxel::vertex::{flags, ChunkVertex};
use glam::Vec3;

/// Cached plane/axis frame for emitting intact strips and deformed sub-triangles.
#[derive(Clone, Copy)]
pub(super) struct FaceFrame {
    pub(super) base: ChunkVertex,
    pub(super) n_axis: usize,
    pub(super) plane: f32,
    pub(super) a_axis: usize,
    pub(super) b_axis: usize,
    pub(super) axis_n: Vec3,
}

pub(super) fn emit_flat_strip(
    f: FaceFrame,
    a_start: i32,
    a_end: i32,
    cb: i32,
    out_verts: &mut Vec<ChunkVertex>,
    out_idx: &mut Vec<u32>,
) {
    let corners = [
        (a_start, cb),
        (a_end, cb),
        (a_end, cb + 1),
        (a_start, cb + 1),
    ];
    let mut pts = [Vec3::ZERO; 4];
    for (i, &(a, b)) in corners.iter().enumerate() {
        let mut p = [0.0f32; 3];
        p[f.n_axis] = f.plane;
        p[f.a_axis] = a as f32;
        p[f.b_axis] = b as f32;
        pts[i] = Vec3::from_array(p);
    }
    let flip = (pts[1] - pts[0]).cross(pts[2] - pts[0]).dot(f.axis_n) < 0.0;
    let span = (a_end - a_start).clamp(0, 255) as u8;
    let uvs = [[0, 0], [span, 0], [span, 1], [0, 1]];
    let order = if flip { [0, 3, 2, 1] } else { [0, 1, 2, 3] };
    let v_base = out_verts.len() as u32;
    for idx in order {
        out_verts.push(ChunkVertex {
            pos: pts[idx].to_array(),
            u: uvs[idx][0],
            v: uvs[idx][1],
            flags: f.base.flags & !flags::FINE_UV,
            ..f.base
        });
    }
    out_idx.extend([
        v_base,
        v_base + 1,
        v_base + 2,
        v_base,
        v_base + 2,
        v_base + 3,
    ]);
}

pub(super) fn emit_deformed_cell(
    f: FaceFrame,
    ca: i32,
    cb: i32,
    def: ArmorFaceDeform,
    cfg: &ArmorDeformConfig,
    out_verts: &mut Vec<ChunkVertex>,
    out_idx: &mut Vec<u32>,
) {
    let dent = sanitize_signed(def.dent);
    let disp = if dent.abs() >= cfg.min_dent.max(0.0) {
        dent * cfg.max_inset.max(0.0)
    } else {
        -cfg.max_inset.max(0.0) * cfg.normal_only_bevel.clamp(0.0, 1.0)
    };
    let make_pt = |da: f32, db: f32, dn: f32| {
        let mut p = [0.0f32; 3];
        p[f.n_axis] = f.plane;
        p[f.a_axis] = ca as f32 + da;
        p[f.b_axis] = cb as f32 + db;
        Vec3::from_array(p) + f.axis_n * dn
    };
    let corners = [
        (make_pt(0.0, 0.0, 0.0), [0.0, 0.0]),
        (make_pt(1.0, 0.0, 0.0), [1.0, 0.0]),
        (make_pt(1.0, 1.0, 0.0), [1.0, 1.0]),
        (make_pt(0.0, 1.0, 0.0), [0.0, 1.0]),
    ];
    let center = make_pt(0.5, 0.5, disp);
    let c_uv = encode_fine_uv(0.5, 0.5);
    let bias = sanitize_normal_offset(def.normal_offset, f.axis_n);
    let out_flags = f.base.flags | flags::FINE_UV;

    for edge in 0..4 {
        let (mut v0, mut u0) = corners[edge];
        let (mut v1, mut u1) = corners[(edge + 1) % 4];
        let mut geo_n = (v1 - v0).cross(center - v0).normalize_or_zero();
        if geo_n.dot(f.axis_n) < 0.0 {
            std::mem::swap(&mut v0, &mut v1);
            std::mem::swap(&mut u0, &mut u1);
            geo_n = -geo_n;
        }
        let final_n = match bias {
            Some(off) => {
                let blended = (geo_n * 0.6 + off * 0.4).normalize_or_zero();
                if blended.dot(f.axis_n) > 0.1 {
                    blended
                } else {
                    geo_n
                }
            }
            None => geo_n,
        };
        let norm_code = quantize_sloped_normal(final_n);
        let v_base = out_verts.len() as u32;
        for (pos, uv) in [
            (v0, encode_fine_uv(u0[0], u0[1])),
            (v1, encode_fine_uv(u1[0], u1[1])),
            (center, c_uv),
        ] {
            out_verts.push(ChunkVertex {
                pos: pos.to_array(),
                normal: norm_code,
                u: uv[0],
                v: uv[1],
                flags: out_flags,
                ..f.base
            });
        }
        out_idx.extend([v_base, v_base + 1, v_base + 2]);
    }
}

pub(super) fn push_raw_quad(
    quad: [ChunkVertex; 4],
    out_verts: &mut Vec<ChunkVertex>,
    out_idx: &mut Vec<u32>,
) {
    let base = out_verts.len() as u32;
    out_verts.extend_from_slice(&quad);
    out_idx.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
}

pub(super) fn span_axes(face: u8) -> (usize, usize) {
    match face {
        0 | 1 => (2, 1),
        2 | 3 => (0, 2),
        _ => (0, 1),
    }
}

pub(super) fn axis_bounds(quad: &[ChunkVertex; 4], axis: usize) -> (f32, f32) {
    let mut lo = f32::MAX;
    let mut hi = f32::MIN;
    for v in quad {
        lo = lo.min(v.pos[axis]);
        hi = hi.max(v.pos[axis]);
    }
    (lo, hi)
}

pub(super) fn is_int_span(lo: f32, hi: f32) -> bool {
    (lo - lo.round()).abs() < 1e-4 && (hi - hi.round()).abs() < 1e-4 && hi - lo >= 0.99
}

pub(super) fn sanitize_signed(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(-1.0, 1.0)
    } else {
        0.0
    }
}

pub(super) fn has_nonzero_normal(n: [f32; 3]) -> bool {
    n.iter().all(|v| v.is_finite()) && Vec3::from_array(n).length_squared() > 1e-4
}

fn sanitize_normal_offset(n: [f32; 3], axis_n: Vec3) -> Option<Vec3> {
    if !has_nonzero_normal(n) {
        return None;
    }
    let dir = Vec3::from_array(n).normalize_or_zero();
    (dir.dot(axis_n) > 0.1).then_some(dir)
}
