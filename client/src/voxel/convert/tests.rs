use super::*;

fn quad(face: u8, corners: [[f32; 3]; 4]) -> Vec<RawVertex> {
    corners
        .map(|pos| RawVertex {
            pos,
            face,
            texture: 7,
            ao: 9,
            sky_light: 200,
            block_light: 5,
            flags: 1,
            uv: [0.; 2],
        })
        .to_vec()
}

fn uvs(part: &MeshPart) -> Vec<[u8; 2]> {
    part.vertices.iter().map(|v| [v.u, v.v]).collect()
}

#[test]
fn a_card_keeps_its_rank_in_u() {
    for rank in 0..=4u8 {
        let raw: Vec<RawVertex> = [0.25, 31. / 32., 31. / 32., 0.25]
            .map(|u| RawVertex {
                pos: [0.; 3],
                face: 2,
                texture: 7,
                ao: 0,
                sky_light: 255,
                block_light: 0,
                flags: flags::CARD,
                uv: [u + f32::from(rank), 0.5],
            })
            .to_vec();
        let part = to_part(&raw, &[]);
        assert!(part.vertices.iter().all(|v| card_rank(v) == rank));
        assert_eq!((part.vertices[1].u % 32, part.vertices[0].v), (31, 16));
    }
}

#[test]
fn side_faces_put_v_zero_at_the_top_and_mirror_with_direction() {
    // +X face at x=1: vertices (z, y) = (0,0) (0,1) (1,1) (1,0). Right is -Z.
    let q = quad(0, [[1., 0., 0.], [1., 1., 0.], [1., 1., 1.], [1., 0., 1.]]);
    assert_eq!(
        uvs(&to_part(&q, &[0, 1, 2])),
        [[1, 1], [1, 0], [0, 0], [0, 1]]
    );
    // -X face is the mirror image: right is +Z.
    let q = quad(1, [[0., 0., 0.], [0., 1., 0.], [0., 1., 1.], [0., 0., 1.]]);
    assert_eq!(
        uvs(&to_part(&q, &[0, 1, 2])),
        [[0, 1], [0, 0], [1, 0], [1, 1]]
    );
}

#[test]
fn merged_quads_count_blocks_and_data_is_carried_over() {
    // A 3 wide, 2 high -Z face (right is -X): x runs 4..1, y runs 5..7.
    let q = quad(5, [[4., 5., 0.], [4., 7., 0.], [1., 7., 0.], [1., 5., 0.]]);
    let part = to_part(&q, &[0, 1, 2, 0, 2, 3]);
    assert_eq!(uvs(&part), [[0, 2], [0, 0], [3, 0], [3, 2]]);
    let v = part.vertices[0];
    assert_eq!(
        (v.tile, v.ao, v.sky_light, v.block_light, v.flags, v.normal),
        (7, 3, 200, 5, 1, 5)
    );
    assert!(part.is_valid());
}

#[test]
fn a_water_surface_carries_its_flow_instead_of_texture_corners() {
    let mut q = quad(2, [[0., 1., 0.], [0., 1., 1.], [1., 1., 1.], [1., 1., 0.]]);
    for v in &mut q {
        (v.flags, v.uv) = (flags::LIQUID, [FASTEST_FLOW, -9.]);
    }
    assert_eq!(uvs(&to_part(&q, &[]))[0], [127, -127i8 as u8]);
    q.iter_mut().for_each(|v| v.uv = [0.; 2]);
    assert!(uvs(&to_part(&q, &[])).iter().all(|uv| *uv == [0, 0]));
    // Corners pressed under ice are no liquid surface and follow the position.
    let mut edge = q.clone();
    edge.iter_mut().for_each(|v| v.pos[0] += 5.);
    edge[2].flags = 0;
    assert_eq!(uvs(&to_part(&edge, &[]))[1..3], [[0, 0], [6, 1]]);
    // Lava keeps its texture corners.
    q.iter_mut().for_each(|v| v.flags |= flags::EMISSIVE);
    assert_eq!(uvs(&to_part(&q, &[]))[2], [1, 1]);
}

#[test]
fn top_face_uses_x_and_z() {
    let q = quad(2, [[0., 1., 0.], [0., 1., 2.], [4., 1., 2.], [4., 1., 0.]]);
    assert_eq!(
        uvs(&to_part(&q, &[0, 1, 2])),
        [[0, 0], [0, 2], [4, 2], [4, 0]]
    );
}

#[test]
fn cards_keep_their_own_texture_coordinates() {
    let mut q = quad(
        2,
        [[0.1, 0., 0.], [1.7, 0., 0.3], [1.7, 1., 0.3], [0.1, 1., 0.]],
    );
    for (v, uv) in q
        .iter_mut()
        .zip([[0.25, 1.], [0.75, 1.], [0.75, 0.], [0.25, 0.]])
    {
        (v.flags, v.uv) = (flags::CARD, uv);
    }
    let part = to_part(&q, &[0, 1, 2, 0, 2, 3]);
    assert_eq!(uvs(&part), [[8, 32], [24, 32], [24, 0], [8, 0]]);
    assert!(part
        .vertices
        .iter()
        .all(|v| v.flags == flags::CARD | flags::FINE_UV));
}

#[test]
fn every_water_tone_is_still_water_not_a_card() {
    for tone in 0..4u8 {
        assert!(!flags::is_card(tone << 4));
        assert!(!flags::is_card((tone << 4) | flags::LIQUID));
    }
    assert!(flags::is_card(flags::CARD | flags::FINE_UV));
}

#[test]
fn incomplete_trailing_group_is_tolerated() {
    let q = quad(4, [[0., 0., 1.], [1., 0., 1.], [1., 1., 1.], [0., 1., 1.]]);
    assert_eq!(uvs(&to_part(&q[..3], &[])), [[0, 0]; 3]);
}

#[test]
fn narrow_box_face_keeps_its_strip_of_the_cell() {
    // A 10/32-wide, 12/32-tall back (-z) face of a box inside the cell.
    let (x0, x1, y0, y1) = (0.25f32, 0.5625, 0.1875, 0.5); // seen from outside u runs against +x
    let q = quad(
        5,
        [[x1, y0, 0.0], [x0, y0, 0.0], [x0, y1, 0.0], [x1, y1, 0.0]],
    );
    let part = to_part(&q, &[0, 1, 2, 0, 2, 3]);
    assert!(part.vertices.iter().all(|v| v.flags & flags::FINE_UV != 0));
    let us: Vec<u8> = part.vertices.iter().map(|v| v.u).collect();
    let vs: Vec<u8> = part.vertices.iter().map(|v| v.v).collect();
    assert_eq!((us.iter().min(), us.iter().max()), (Some(&14), Some(&24)));
    assert_eq!((vs.iter().min(), vs.iter().max()), (Some(&16), Some(&26)));
}
