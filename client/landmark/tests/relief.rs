//! 从渲染器收到的三角网格核对悬跨、接缝和近景交接。
use mw_landmark::Relief;
use mw_scene::voxel::SpaceId;
use mw_world::{BlockPos, Coord, Face};

#[test]
fn empty_or_inverted_spans_do_not_draw() {
    assert!(Relief::new([]).is_none());
    assert!(Relief::new([(BlockPos::new(1, 5, 1), 4, 0)]).is_none());
}

#[test]
fn open_underside_across_chunk_edges_and_near_handoff() {
    let edges: [Coord; 5] = [-80_000_000_000, -16, 0, 16, 80_000_000_000];
    for edge in edges {
        let first = BlockPos::new(edge - 1, 15, -1);
        let next = BlockPos::new(edge, 15, -1);
        let mut relief = Relief::new([(first, 16, 7), (next, 16, 7)]).unwrap();
        let id = SpaceId(17);
        let frame = relief.draw(id, |_| false);
        assert_eq!(frame.meshes.len(), 4);
        assert_eq!(frame.place.at.x, (edge - 16) as f64);
        for mesh in &frame.meshes {
            assert!(mesh.opaque.is_valid());
            // 每段只剩外侧、前后和顶或底，横纵接缝上都没有内壁。
            assert_eq!(mesh.opaque.indices.len(), 4 * 6);
            let inward = if mesh.key[0] == 0 {
                Face::PosX
            } else {
                Face::NegX
            };
            let cap = if mesh.key[1] == 0 {
                Face::NegY
            } else {
                Face::PosY
            };
            let vertices = &mesh.opaque.vertices;
            assert!(vertices.iter().any(|v| v.normal == cap as u8));
            for v in vertices {
                let y = mesh.origin()[1] + f64::from(v.pos[1]);
                assert!((15.0..=17.0).contains(&y));
                assert_ne!(v.normal, inward as u8);
                assert_eq!(v.tile, 7);
            }
        }
        assert!(relief.draw(id, |_| false).meshes.is_empty());
        let partial = relief.draw(id, |c| c == first.chunk());
        assert_eq!(partial.removed, [[0, 0, 0]]);
        assert!(!partial.hidden);
        assert!(relief.draw(id, |_| true).hidden);
        assert_eq!(relief.draw(id, |_| false).meshes, frame.meshes);
    }
}
