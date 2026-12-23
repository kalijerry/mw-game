//! Unit tests for GPU-independent armor overlay geometry, UV rotation, LOD culling, and pose transforms.

use super::*;
use glam::DQuat;
use mw_world::Coord;
use std::f64::consts::FRAC_PI_2;

#[test]
fn empty_and_zero_effect_lists_stay_empty() {
    let lod = ArmorOverlayLod::default();
    assert!(ArmorOverlayList::new().is_empty());
    assert!(ArmorOverlayList::build(&[], DVec3::ZERO, &lod).is_empty());

    let idle = ArmorOverlayEntry::default();
    assert!(!idle.has_visible_effect());
    assert!(ArmorOverlayList::build(&[idle], DVec3::ZERO, &lod).is_empty());
}

#[test]
fn all_six_faces_emit_outward_ccw_offset_quads_under_placement() {
    let placement = Placement {
        at: DVec3::new(1200.5, 42.0, -980.25),
        turn: DQuat::from_rotation_y(FRAC_PI_2),
    };
    let cell: [Coord; 3] = [3, -2, 5];
    let entries: Vec<_> = (0..6u8)
        .map(|face| ArmorOverlayEntry {
            cell,
            face,
            strip_axis: StripAxis::U,
            damage: 0.5,
            dent: 0.25,
            scorch: 0.1,
            seam_mask: SEAM_NEG_V,
            light: [0.4, 0.9],
            placement,
        })
        .collect();

    let list = ArmorOverlayList::build(&entries, placement.at, &ArmorOverlayLod::default());
    assert_eq!(list.quad_count(), 6);
    assert_eq!(list.vertices.len(), 24);
    assert_eq!(list.indices.len(), 36);

    for (face, &(n, _, _)) in ARMOR_FACES.iter().enumerate() {
        let v = &list.vertices[face * 4..face * 4 + 4];
        let expected_n = (placement.turn * DVec3::new(n[0] as f64, n[1] as f64, n[2] as f64))
            .as_vec3()
            .normalize();
        let p = |k: usize| DVec3::from_array(v[k].pos);
        let cross = (p(1) - p(0)).cross(p(2) - p(0)).as_vec3();
        assert!(
            cross.dot(expected_n) > 0.5,
            "face {face} winding must face outward"
        );
        let cell_center = placement.at + placement.turn * DVec3::new(3.5, -1.5, 5.5);
        for vert in v {
            let rel = DVec3::from_array(vert.pos) - cell_center;
            let dist = rel.dot(expected_n.as_dvec3());
            assert!(
                (dist - (0.5 + f64::from(SURFACE_OFFSET))).abs() < 1e-5,
                "face {face} offset mismatch: {dist}"
            );
            assert!((Vec3::from_array(vert.normal) - expected_n).length() < 1e-5);
            assert_eq!(vert.light, [0.4, 0.9]);
        }
    }
}

#[test]
fn strip_axis_rotates_uv_and_seam_mask_orthogonally_without_flipping_winding() {
    let base_entry = ArmorOverlayEntry {
        cell: [0, 0, 0],
        face: 4, // +Z: right=+X, up=+Y
        damage: 0.6,
        seam_mask: SEAM_NEG_U | SEAM_POS_V,
        ..Default::default()
    };
    let mut u_list = ArmorOverlayList::new();
    u_list.push(&ArmorOverlayEntry {
        strip_axis: StripAxis::U,
        ..base_entry
    });
    let mut v_list = ArmorOverlayList::new();
    v_list.push(&ArmorOverlayEntry {
        strip_axis: StripAxis::V,
        ..base_entry
    });

    for (vu, vv) in u_list.vertices.iter().zip(&v_list.vertices) {
        assert_eq!(
            vu.pos, vv.pos,
            "UV rotation must preserve vertex winding/positions"
        );
        assert_eq!(vu.normal, vv.normal);
        assert_eq!(vv.uv, [1.0 - vu.uv[1], vu.uv[0]]);
    }

    // SEAM_NEG_U (s=0) maps to uv.y=0 (SEAM_NEG_V) and SEAM_POS_V (t=1) maps to uv.x=0 (SEAM_NEG_U).
    let expected_rotated = SEAM_NEG_V | SEAM_NEG_U;
    assert_eq!(
        rotate_seam_mask(base_entry.seam_mask, StripAxis::V),
        expected_rotated
    );
    assert_eq!(v_list.vertices[0].params[3] as u8, expected_rotated);
}

#[test]
fn lod_culls_fine_detail_while_preserving_high_priority_breaks_and_scorches() {
    let lod = ArmorOverlayLod {
        detail_distance: 20.0,
        max_distance: 60.0,
        min_dent: 0.1,
        min_damage: 0.2,
        priority_damage: 0.8,
        priority_scorch: 0.6,
    };
    let subtle = ArmorOverlayEntry {
        cell: [0, 0, 0],
        face: 2,
        dent: 0.2,
        damage: 0.25,
        ..Default::default()
    };
    let broken_seam = ArmorOverlayEntry {
        cell: [1, 0, 0],
        face: 2,
        damage: 0.9,
        ..Default::default()
    };
    let heavy_scorch = ArmorOverlayEntry {
        cell: [2, 0, 0],
        face: 2,
        scorch: 0.7,
        ..Default::default()
    };
    let tiny_noise = ArmorOverlayEntry {
        cell: [3, 0, 0],
        face: 2,
        dent: 0.02,
        damage: 0.05,
        ..Default::default()
    };
    let all = [subtle, broken_seam, heavy_scorch, tiny_noise];

    // Near: keeps subtle, broken, scorch; drops below min thresholds.
    let near = ArmorOverlayList::build(&all, DVec3::new(0.0, 5.0, 0.0), &lod);
    assert_eq!(near.quad_count(), 3);

    // Mid (35 blocks away): drops subtle detail, keeps high-priority break & scorch.
    let mid = ArmorOverlayList::build(&all, DVec3::new(0.0, 35.0, 0.0), &lod);
    assert_eq!(mid.quad_count(), 2);

    // Far (80 blocks away): culls everything beyond max_distance.
    let far = ArmorOverlayList::build(&all, DVec3::new(0.0, 80.0, 0.0), &lod);
    assert!(far.is_empty());
}

#[test]
fn sanitizes_invalid_inputs_and_keeps_chunk_vertex_twenty_bytes() {
    assert_eq!(crate::voxel::vertex::VERTEX_BYTES, 20);

    let bad_face = ArmorOverlayEntry {
        cell: [0, 0, 0],
        face: 9,
        damage: 1.0,
        ..Default::default()
    };
    let nan_entry = ArmorOverlayEntry {
        cell: [0, 0, 0],
        face: 1,
        damage: f32::NAN,
        dent: 2.5,
        scorch: -1.0,
        light: [f32::NAN, 3.0],
        ..Default::default()
    };
    let list = ArmorOverlayList::build(
        &[bad_face, nan_entry],
        DVec3::ZERO,
        &ArmorOverlayLod::default(),
    );
    assert_eq!(list.quad_count(), 1);
    let v = list.vertices[0];
    assert_eq!(v.params, [0.0, 1.0, 0.0, 0.0]);
    assert_eq!(v.light, [0.0, 1.0]);
}

#[test]
fn transform_placement_updates_positions_and_normals() {
    let mut list = ArmorOverlayList::new();
    list.push(&ArmorOverlayEntry {
        cell: [0, 0, 0],
        face: 0, // +X
        damage: 0.5,
        ..Default::default()
    });
    let shift = Placement {
        at: DVec3::new(50.0, 10.0, -20.0),
        turn: DQuat::from_rotation_z(FRAC_PI_2),
    };
    let before = list.vertices[0];
    list.transform_placement(shift);
    let after = list.vertices[0];
    let expected_pos = shift.at + shift.turn * DVec3::from_array(before.pos);
    assert!((DVec3::from_array(after.pos) - expected_pos).length() < 1e-6);
    assert!((Vec3::from_array(after.normal) - Vec3::Y).length() < 1e-5);
}

#[test]
fn pure_seam_mask_is_visible_within_detail_distance_and_culled_beyond() {
    let lod = ArmorOverlayLod {
        detail_distance: 24.0,
        max_distance: 80.0,
        ..ArmorOverlayLod::default()
    };
    let pure_seam = ArmorOverlayEntry {
        cell: [0, 0, 0],
        face: 2,
        damage: 0.0,
        dent: 0.0,
        scorch: 0.0,
        seam_mask: SEAM_NEG_U | SEAM_POS_U,
        ..Default::default()
    };
    assert!(pure_seam.has_visible_effect());
    assert!(lod.is_visible(&pure_seam, 10.0 * 10.0));
    assert!(!lod.is_visible(&pure_seam, 30.0 * 30.0));

    let list_near = ArmorOverlayList::build(&[pure_seam], DVec3::new(0.0, 8.0, 0.0), &lod);
    assert_eq!(list_near.quad_count(), 1);
    let list_mid = ArmorOverlayList::build(&[pure_seam], DVec3::new(0.0, 40.0, 0.0), &lod);
    assert!(list_mid.is_empty());

    let no_seam = ArmorOverlayEntry {
        seam_mask: 0,
        ..pure_seam
    };
    assert!(!lod.is_visible(&no_seam, 1.0));
}
