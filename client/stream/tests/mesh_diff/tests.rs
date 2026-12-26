//! 主动注入覆盖、方向、材质和方块差异，不依赖流式任务恰好出错。

use super::*;
use mw_scene::voxel::{ChunkVertex, MeshPart};
use mw_world::BlockId;

fn blank() -> ChunkMesh {
    ChunkMesh {
        key: [-4_294_967_296, -1, 3],
        ..Default::default()
    }
}

// Y=3 的顶面，覆盖 X=[lo, hi)，Z=[4, 5)。
fn top(part: &mut MeshPart, lo: f32, hi: f32) {
    let base = part.vertices.len() as u32;
    part.vertices.extend(
        [[lo, 4.], [lo, 5.], [hi, 5.], [hi, 4.]].map(|[x, z]| ChunkVertex {
            pos: [x, 3., z],
            normal: 2,
            u: 0,
            v: 0,
            tile: 7,
            block_light: 0,
            sky_light: 255,
            ao: 0,
            flags: 0,
        }),
    );
    part.indices.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
}

fn one() -> ChunkMesh {
    let mut mesh = blank();
    top(&mut mesh.opaque, 1., 2.);
    mesh
}

const POS: At = [-68_719_476_735, -14, 52];

#[test]
fn split_permuted_and_retriangulated_faces_cover_the_same_units() {
    let mut merged = blank();
    top(&mut merged.opaque, 1., 5.);
    let mut split = blank();
    top(&mut split.opaque, 3., 5.);
    top(&mut split.opaque, 1., 3.);
    // 第一块换对角线，两个矩形的三角形穿插排列。
    split.opaque.indices = vec![1, 2, 3, 4, 5, 6, 1, 3, 0, 4, 6, 7];
    assert_ne!(split.opaque, merged.opaque);
    let report = compare(&merged, &split, None);
    assert!(report.changes.is_empty() && report.unsupported.is_empty());
}

#[test]
fn missing_extra_reversed_and_replaced_faces_have_exact_world_positions() {
    let expected = one();
    let check = |mesh: &ChunkMesh, mark: char, detail: &str| {
        let r = compare(&expected, mesh, None);
        assert_eq!(r.changes.len(), 1, "{}", r.render(None));
        let change = &r.changes[0];
        assert_eq!((change.pos, change.mark), (POS, mark));
        assert!(change.detail.contains("不透明层 预期 +Y 材质 7 "));
        assert!(change.detail.contains(detail), "{}", change.detail);
        let text = r.render(None);
        assert!(text.contains("首处差异 [-68719476735, -14, 52]"));
        assert!(text.contains("切片 Y=-14"));
        assert!(text.contains(&format!(".{mark}..............")));
        assert!(!r
            .render(Some(-13))
            .contains(&format!(".{mark}..............")));
    };
    check(&blank(), '-', "实际 无");
    let mut duplicate = expected.clone();
    duplicate.opaque.indices.extend_from_within(..);
    check(&duplicate, '+', "×2");
    let mut flipped = expected.clone();
    for v in &mut flipped.opaque.vertices {
        v.normal = 3;
    }
    flipped.opaque.indices.reverse();
    check(&flipped, 'D', "实际 -Y");
    let mut winding = expected.clone();
    winding.opaque.indices.reverse();
    check(&winding, 'D', "反绕序");
    let mut tile = expected.clone();
    for v in &mut tile.opaque.vertices {
        v.tile = 42;
    }
    check(&tile, 'M', "实际 +Y 材质 42");
}

#[test]
fn every_plane_uses_the_owning_voxel_even_on_negative_axes() {
    let origin = blank().key.map(|v| v * Coord::from(CHUNK_SIZE));
    for normal in 0u8..6 {
        let axis = usize::from(normal / 2);
        let mut mesh = one();
        for vertex in &mut mesh.opaque.vertices {
            vertex.pos.swap(1, axis);
            vertex.normal = normal;
        }
        let mut at = [1, 3, 4];
        at.swap(1, axis);
        at[axis] -= Coord::from(normal.is_multiple_of(2));
        let expected: At = std::array::from_fn(|i| origin[i] + at[i]);
        let r = compare(&mesh, &blank(), None);
        assert_eq!(r.changes[0].pos, expected);
    }
}

#[test]
fn transparent_faces_do_not_hide_missing_opaque_ones() {
    let expected = one();
    let mut moved = blank();
    moved.translucent = expected.opaque.clone();
    let r = compare(&expected, &moved, None);
    assert_eq!(r.changes.len(), 2);
    assert!(r.changes[0].detail.starts_with("不透明层"));
    assert!(r.changes[1].detail.starts_with("透明层"));
    assert!(r.render(None).contains(".*.............."));
}

#[test]
fn block_differences_precede_mesh_differences_and_have_their_own_marks() {
    let mut a = Chunk::default();
    let mut b = Chunk::default();
    for (x, old, new) in [(1, 1, 0), (2, 0, 2), (3, 3, 4)] {
        let p = LocalPos::new(x, 2, 4);
        a.set(p, BlockId(old));
        b.set(p, BlockId(new));
    }
    let r = compare(&one(), &blank(), Some((&a, &b)));
    assert_eq!(r.changes[0].pos, POS);
    assert_eq!(r.changes[0].detail, "方块预期 1，实际 0");
    let marks: String = r.changes.iter().map(|c| c.mark).collect();
    assert_eq!(marks, "bBT-");
    assert!(r.render(None).contains(".*BT............"));
}

#[test]
fn unsupported_triangles_are_listed_even_when_inputs_are_identical() {
    let mut mesh = blank();
    top(&mut mesh.opaque, 0.5, 1.);
    mesh.opaque.indices.extend([0, 2, 99]);
    let text = compare(&mesh, &mesh, None).render(None);
    assert!(text.contains("未支持 预期 不透明层 非整格或越界顶点 ×2"));
    assert!(text.contains("未支持 实际 不透明层 顶点索引越界"));
}
