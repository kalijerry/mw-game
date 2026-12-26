//! 按区块参照排序后逐段追加，与实际批计划逐条核对。
use super::super::arena::Slice;
use super::super::batch::{sort_opaque, DrawEntry};
use super::super::chunk_table::GpuChunk;
use super::super::facing::{arrange, FaceGroups};
use super::super::facing_tests::cube;
use super::*;
use mw_scene::voxel::MeshPart;

fn mesh(page: u32, base_vertex: u32, quads: u32) -> GpuChunk {
    GpuChunk {
        opaque: Some(Slice {
            page,
            base_vertex,
            vertex_count: quads * quads::CORNERS,
        }),
        faces: FaceGroups::whole(quads),
        ..Default::default()
    }
}

fn check(
    table: &ChunkTable,
    eye: Vec3,
    facing: Facing,
    scratch: &mut Scratch,
    plan: &mut BatchPlan,
) {
    let mut order = NearFar::default();
    order.sort(table, eye, 0..table.len() as u32);
    plan_opaque(table, &order, facing, scratch, plan);

    // 先排区块，再拆出各段，避免等距同坐标的段被不稳定排序打乱。
    let mut entries = Vec::new();
    for (slot, &key) in (0..).zip(table.keys()) {
        let Some(part) = &table.chunk(slot).opaque else {
            continue;
        };
        entries.push(DrawEntry {
            key,
            page: part.page,
            dist_sq: distance_sq(table, slot, eye),
            base_vertex: part.base_vertex,
            first_index: 0,
            index_count: 0,
            slot,
        });
    }
    sort_opaque(&mut entries);
    let mut want = BatchPlan::default();
    for e in entries {
        let [x, y, z, _] = table.origins()[e.slot as usize];
        let faces = &table.chunk(e.slot).faces;
        faces.spans(Vec3::new(x, y, z), facing, |span, sides| {
            for cmd in quads::commands(e.base_vertex, span, sides, e.slot) {
                want.push(e.page, cmd);
            }
        });
    }
    assert_eq!(*plan, want);
    assert!(scratch.pages.iter().all(|(_, cmds)| cmds.is_empty()));
    if plan.runs.is_empty() {
        return;
    }
    assert_eq!(scratch.pages.len(), plan.runs.len());
    assert!(scratch.lookup.len() < plan.runs.len() * 4);
    for ((page, cmds), run) in scratch.pages.iter().zip(&plan.runs) {
        assert_eq!(*page, run.page);
        assert!(cmds.capacity() <= run.cmd_count as usize * 4);
    }
}

#[test]
fn switching_between_sparse_single_multiple_and_empty_pages() {
    let mut scratch = Scratch::default();
    let mut plan = BatchPlan::default();
    let high = u32::MAX;
    let eye = Vec3::splat(8.);
    for pages in [
        &[0, 0][..],
        &[high, 1, 0, high],
        &[high, high],
        &[],
        &[17, 33, 1, 17], // 页号低位冲突，下一帧还会在它们前面插页。
        &[17, 33, 1, 0, 17],
        &[high, 2, 2, 0, 1],
        &[1],
    ] {
        let mut table = ChunkTable::default();
        for (x, &page) in (0..).zip(pages) {
            table.insert([2 - x, 0, 0], mesh(page, 4, quads::MAX_QUADS * 2 + 1));
        }
        table.insert([8, 0, 0], mesh(7, 0, 0));
        table.insert([9, 0, 0], GpuChunk::default());
        check(&table, eye, Facing::Eye(eye), &mut scratch, &mut plan);
    }
}

#[test]
fn back_faces_neither_allocate_pages_nor_evict_the_previous_buffers() {
    let mut part = MeshPart::default();
    cube(&mut part, Vec3::ZERO, 0);
    part.indices.truncate(6); // 只留下朝向正 X 的面。
    let (_, faces) = arrange(&part);
    let mut table = ChunkTable::default();
    for (x, page) in (0..).zip(0..127) {
        let mut chunk = mesh(page, 0, 1);
        chunk.faces = faces.clone();
        table.insert([x, 0, 0], chunk);
    }
    let mut scratch = Scratch::default();
    let mut plan = BatchPlan::default();
    let front = Facing::Light(Vec3::X);
    let back = Facing::Light(Vec3::NEG_X);
    check(&table, Vec3::ZERO, back, &mut scratch, &mut plan);
    assert_eq!(scratch.pages.capacity(), 0);
    for facing in [front, back, front] {
        check(&table, Vec3::ZERO, facing, &mut scratch, &mut plan);
        assert_eq!(scratch.pages.len(), table.len());
        assert!(scratch.pages.iter().all(|(_, cmds)| cmds.capacity() > 0));
    }
}

#[test]
fn page_buffers_do_not_accumulate_individual_peaks() {
    let mut scratch = Scratch::default();
    let mut plan = BatchPlan::default();
    for peak in 0..8 {
        let mut table = ChunkTable::default();
        for (x, page) in (0..).zip(0..8) {
            let n = if peak == page {
                128 * quads::MAX_QUADS
            } else {
                1
            };
            table.insert([x, 0, 0], mesh(page, 0, n));
        }
        let eye = Vec3::splat(peak as f32 * 16.);
        check(&table, eye, Facing::Eye(eye), &mut scratch, &mut plan);
    }
}

#[test]
fn moving_eye_and_sun_keep_each_chunks_face_groups_in_order() {
    let mut part = MeshPart::default();
    for x in 0..34 {
        let at = Vec3::new((x % 16) as f32, (x / 16) as f32, 0.);
        cube(&mut part, at, 0);
    }
    // 最后一片加反面，与前面的单面段用不同的索引。
    let last = part.vertices.len() as u32 - 4;
    part.indices.extend([0, 2, 1, 0, 3, 2].map(|i| last + i));
    let (vertices, faces) = arrange(&part);
    let mut table = ChunkTable::default();
    for (x, page) in [(1, 6), (0, 0), (-1, 6)] {
        let mut chunk = mesh(page, 20, vertices.len() as u32 / quads::CORNERS);
        chunk.faces = faces.clone();
        table.insert([x, 0, 0], chunk);
    }
    let mut scratch = Scratch::default();
    let mut plan = BatchPlan::default();
    for eye in [Vec3::splat(50.), Vec3::splat(8.), Vec3::splat(-50.)] {
        for facing in [Facing::Eye(eye), Facing::Light(-Vec3::ONE)] {
            check(&table, eye, facing, &mut scratch, &mut plan);
            assert!(plan.cmds.iter().any(|cmd| cmd.first_index != 0));
            assert!(plan.cmds.len() > table.len() * 2);
        }
    }
}
