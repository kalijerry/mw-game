//! [`drop_pose_meshes`] 单元测试：平滑法线、立体轮廓回退、堆叠微偏角与大坐标精度。

use super::*;
use crate::voxel::vertex::{flags, turned_direction, TURNED_FIRST, TURNED_RINGS, TURNED_STEPS};
use glam::{Quat, Vec3};

fn pose(pos: [f64; 3], rot: Quat, shape: DropShape, copies: u8) -> DropPose {
    DropPose {
        id: 1,
        pos,
        lift: 0.0,
        rot,
        scale: [1.0; 3],
        ground_y: pos[1],
        shadow_alpha: 0.5,
        shape,
        copies,
        item_id: 7,
        block_light: 17,
        sky_light: 238,
        seed: 0x1234_5678_9abc_def0,
    }
}

#[test]
fn pose_cube_uses_turned_normals_without_axis_snapping() {
    let p = pose(
        [4.5, 8.0, 4.5],
        Quat::from_rotation_y(0.35),
        DropShape::Cube {
            tiles: [1, 2, 3, 4, 5, 6],
        },
        1,
    );
    let mesh = &drop_pose_meshes(&[p], 3, |_| None)[0];
    let max_turned = TURNED_FIRST + TURNED_RINGS * TURNED_STEPS - 1;
    assert_eq!(mesh.revision, 3);
    assert!(mesh.opaque.is_valid());
    let front_n = mesh.opaque.vertices[0].normal;
    assert!(
        (TURNED_FIRST..=max_turned).contains(&front_n),
        "expected turned normal in {TURNED_FIRST}..={max_turned}, got {front_n}"
    );
    let expected = p.rot * Vec3::X;
    assert!(turned_direction(front_n).dot(expected) > 0.94);
}

#[test]
fn sprite_uses_outline_quads_and_falls_back_to_thin_box() {
    let sample = held::slab(
        &[255, 0, 0, 255, 255, 0, 0, 255, 0, 0, 0, 0, 255, 0, 0, 255],
        2,
        2,
        held::Grip::Base,
    );
    let p = pose(
        [2.5, 4.0, 2.5],
        Quat::IDENTITY,
        DropShape::Sprite { tile: 11 },
        1,
    );
    let with_outline = &drop_pose_meshes(&[p], 1, |id| (id == 7).then_some(sample.as_slice()))[0];
    assert!(with_outline.opaque.is_valid());
    assert_eq!(with_outline.opaque.vertices.len(), sample.len() * 4);
    assert!(with_outline
        .opaque
        .vertices
        .iter()
        .all(|v| v.tile == 11 && v.flags == flags::FINE_UV));

    let low = with_outline
        .opaque
        .vertices
        .iter()
        .map(|v| v.pos[1])
        .fold(f32::MAX, f32::min);
    assert!((low - 4.0).abs() < 1e-4, "low={low}");

    let fallback = &drop_pose_meshes(&[p], 2, |_| None)[0];
    assert_eq!(fallback.opaque.vertices.len(), 24);
    assert!(fallback
        .opaque
        .vertices
        .iter()
        .all(|v| v.flags == 0 && v.tile == 11));
    let empty = &drop_pose_meshes(&[p], 2, |_| Some(&[]))[0];
    assert_eq!(empty.opaque.vertices.len(), 24);
}

#[test]
fn gear_and_squashed_cube_keep_bottom_grounded() {
    let mut cube = pose(
        [1.5, 4.0, 2.5],
        Quat::from_rotation_y(0.25),
        DropShape::Cube { tiles: [3; 6] },
        1,
    );
    cube.scale = [1.2, 0.7, 1.2];
    let cube_mesh = &drop_pose_meshes(&[cube], 1, |_| None)[0];
    let cube_low = cube_mesh
        .opaque
        .vertices
        .iter()
        .map(|v| v.pos[1])
        .fold(f32::MAX, f32::min);
    assert!((cube_low - 4.0).abs() < 1e-4, "cube_low={cube_low}");

    let gear = pose(
        [1.5, 4.0, 2.5],
        Quat::from_rotation_y(0.7),
        DropShape::Gear {
            kind: held::GearKind::Sword,
            tiles: [1, 2, 3, 4, 5],
        },
        1,
    );
    let gear_mesh = &drop_pose_meshes(&[gear], 1, |_| None)[0];
    assert!(gear_mesh.opaque.is_valid());
    let gear_low = gear_mesh
        .opaque
        .vertices
        .iter()
        .map(|v| v.pos[1])
        .fold(f32::MAX, f32::min);
    assert!((gear_low - 4.0).abs() < 1e-4, "gear_low={gear_low}");
}

#[test]
fn stacked_copies_get_deterministic_micro_angles() {
    let p = pose(
        [2.5, 4.0, 2.5],
        Quat::IDENTITY,
        DropShape::Cube { tiles: [1; 6] },
        4,
    );
    let a = &drop_pose_meshes(&[p], 1, |_| None)[0];
    let b = &drop_pose_meshes(&[p], 1, |_| None)[0];
    assert_eq!(a.opaque.vertices, b.opaque.vertices);
    assert_eq!(a.opaque.vertices.len(), 24 * 4);
    let n0 = a.opaque.vertices[0].normal;
    let n1 = a.opaque.vertices[24].normal;
    let n2 = a.opaque.vertices[48].normal;
    assert!(
        n0 != n1 || n1 != n2,
        "stacked copies must not stay strictly coplanar"
    );
}

#[test]
fn zero_scale_is_skipped_and_far_coords_stay_precise() {
    const FAR: f64 = 99_999_989_760.0;
    let mut gone = pose(
        [2.5, 4.0, 2.5],
        Quat::IDENTITY,
        DropShape::Cube { tiles: [1; 6] },
        1,
    );
    gone.scale = [0.0; 3];
    assert!(drop_pose_meshes(&[gone], 1, |_| None).is_empty());

    let near = &drop_pose_meshes(
        &[pose(
            [3.25, 64.5, 7.75],
            Quat::from_rotation_y(0.5),
            DropShape::Cube { tiles: [2; 6] },
            2,
        )],
        1,
        |_| None,
    )[0];
    let far = &drop_pose_meshes(
        &[pose(
            [3.25 - FAR, 64.5, FAR + 7.75],
            Quat::from_rotation_y(0.5),
            DropShape::Cube { tiles: [2; 6] },
            2,
        )],
        1,
        |_| None,
    )[0];
    assert_eq!(far.opaque.vertices, near.opaque.vertices);
}
