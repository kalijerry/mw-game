use super::*;
use mw_scene::voxel::vertex::{ChunkVertex, VERTEX_BYTES};

fn mesh(corners: usize) -> MeshPart {
    MeshPart {
        vertices: vec![ChunkVertex::from_bytes(&[0; VERTEX_BYTES]); corners],
        indices: (0..corners as u32).collect(),
    }
}

#[test]
fn shapes_share_one_buffer_and_keep_their_own_numbering() {
    let packed = pack(
        &[mesh(3), MeshPart::default(), mesh(6)],
        &LayerTable::default(),
    );
    let shape = |first, count, base| Shape { first, count, base };
    assert_eq!(
        packed.shapes,
        [shape(0, 3, 0), shape(3, 0, 3), shape(3, 6, 3)]
    );
    assert_eq!(packed.indices[3..], [0, 1, 2, 3, 4, 5]);
}

#[test]
fn hidden_casters_go_only_into_the_shadow_map() {
    let run = PartRun {
        shape: 0,
        first: 10,
        hidden: 2,
        casts: 5,
        count: 9,
    };
    assert_eq!(Pick::Seen.of(&run), 12..19);
    assert_eq!(Pick::Casting.of(&run), 10..15);
}
