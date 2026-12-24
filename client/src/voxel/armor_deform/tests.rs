//! Unit tests for dirty `16³` chunk armor deformation rebuilds and `turned_normal` quantization.

use super::*;
use crate::voxel::vertex::VERTEX_BYTES;

fn make_top_quad(x0: f32, x1: f32, y: f32, z0: f32, z1: f32) -> MeshPart {
    let base = ChunkVertex {
        pos: [0.0; 3],
        normal: 2, // +Y
        u: 0,
        v: 0,
        tile: 7,
        block_light: 32,
        sky_light: 240,
        ao: 0,
        flags: 0,
    };
    let span_x = (x1 - x0) as u8;
    let span_z = (z1 - z0) as u8;
    MeshPart {
        vertices: vec![
            ChunkVertex {
                pos: [x0, y, z0],
                u: 0,
                v: 0,
                ..base
            },
            ChunkVertex {
                pos: [x0, y, z1],
                u: 0,
                v: span_z,
                ..base
            },
            ChunkVertex {
                pos: [x1, y, z1],
                u: span_x,
                v: span_z,
                ..base
            },
            ChunkVertex {
                pos: [x1, y, z0],
                u: span_x,
                v: 0,
                ..base
            },
        ],
        indices: vec![0, 1, 2, 0, 2, 3],
    }
}

#[test]
fn intact_and_sub_threshold_faces_keep_greedy_merging_and_20b_vertex() {
    assert_eq!(VERTEX_BYTES, 20);
    let mut part = make_top_quad(0.0, 4.0, 1.0, 0.0, 1.0);
    let original = part.clone();
    let cfg = ArmorDeformConfig::default();

    let count_empty = deform_chunk_mesh(&mut part, [0, 0, 0], &[], &cfg);
    assert_eq!(count_empty, 0);
    assert_eq!(part, original);

    let subtle = ArmorFaceDeform {
        local_cell: [1, 0, 0],
        dent: 0.03,
        ..Default::default()
    };
    let count_subtle = deform_chunk_mesh(&mut part, [0, 0, 0], &[subtle], &cfg);
    assert_eq!(count_subtle, 0);
    assert_eq!(part, original);
}

#[test]
fn significant_dent_splits_only_damaged_cell_with_turned_normals_and_fine_uv() {
    let mut part = make_top_quad(0.0, 4.0, 1.0, 0.0, 1.0);
    let cfg = ArmorDeformConfig::default();
    let dent = ArmorFaceDeform {
        local_cell: [1, 0, 0],
        dent: -0.6,
        damage: 0.4,
        normal_offset: [0.0; 3],
    };

    let count = deform_chunk_mesh(&mut part, [0, 0, 0], &[dent], &cfg);
    assert_eq!(count, 1);
    assert!(part.is_valid());

    // Expected geometry: left intact strip [0..1] (1 quad, 6 idx),
    // deformed cell [1..2] (4 triangles, 12 idx), right intact strip [2..4] (1 quad, 6 idx).
    assert_eq!(part.indices.len(), 6 + 12 + 6);

    let fine_verts: Vec<_> = part
        .vertices
        .iter()
        .filter(|v| (v.flags & flags::FINE_UV) != 0)
        .collect();
    assert_eq!(fine_verts.len(), 12);
    for v in &fine_verts {
        assert!(
            (TURNED_FIRST..RING_FIRST).contains(&v.normal),
            "expected turned_normal in 8..=247, got {}",
            v.normal
        );
        assert!(v.u <= FINE_UV_STEPS as u8);
        assert!(v.v <= FINE_UV_STEPS as u8);
    }

    // Center vertex must be recessed below y = 1.0.
    let min_y = fine_verts
        .iter()
        .map(|v| v.pos[1])
        .fold(f32::INFINITY, f32::min);
    assert!((min_y - (1.0 - 0.6 * cfg.max_inset)).abs() < 1e-4);

    // Intact strips must keep axis normal 2 (+Y) without FINE_UV.
    let flat_verts: Vec<_> = part
        .vertices
        .iter()
        .filter(|v| (v.flags & flags::FINE_UV) == 0)
        .collect();
    assert_eq!(flat_verts.len(), 8);
    assert!(flat_verts.iter().all(|v| v.normal == 2));

    // Every emitted triangle must face outward (+Y hemisphere).
    for tri in part.indices.chunks_exact(3) {
        let p0 = Vec3::from_array(part.vertices[tri[0] as usize].pos);
        let p1 = Vec3::from_array(part.vertices[tri[1] as usize].pos);
        let p2 = Vec3::from_array(part.vertices[tri[2] as usize].pos);
        assert!((p1 - p0).cross(p2 - p0).y > 0.0);
    }
}

#[test]
fn chunk_origin_offset_and_normal_quantization_stay_bounded() {
    let mut mesh = ChunkMesh {
        key: [1, 0, -1], // world/vehicle origin [16, 0, -16]
        opaque: make_top_quad(0.0, 2.0, 3.0, 0.0, 1.0),
        ..Default::default()
    };
    let deform = ArmorFaceDeform {
        local_cell: [17, 2, -16],
        dent: f32::NAN,
        damage: 0.2,
        normal_offset: [0.35, 0.92, -0.18],
    };
    let count = rebuild_dirty_armor_chunk(&mut mesh, &[deform], &ArmorDeformConfig::default());
    assert_eq!(count, 1);
    assert!(mesh.opaque.is_valid());

    for n in [
        Vec3::Y,
        Vec3::NEG_X,
        Vec3::new(0.2, 0.95, 0.1),
        Vec3::ZERO,
        Vec3::new(-0.5, 0.7, 0.5),
    ] {
        let code = quantize_sloped_normal(n);
        assert!(
            (TURNED_FIRST..RING_FIRST).contains(&code),
            "code {code} out of 8..=247 for {n:?}"
        );
    }
    assert_eq!(encode_fine_uv(0.5, 1.0), [16, 32]);
    assert_eq!(encode_fine_uv(f32::NAN, 99.0), [0, 255]);
}
