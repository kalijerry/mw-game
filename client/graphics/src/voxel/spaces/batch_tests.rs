//! 附着空间不透明合批单元测试：迟滞阈值、顶点原点烘焙、单双面拆分与预算上限。
use super::batch_plan::*;
use crate::voxel::layers::{dedupe, LayerTable};
use crate::voxel::quads;
use crate::voxel::textures::TileSet;
use mw_scene::voxel::vertex::{ChunkVertex, VERTEX_BYTES};
use mw_scene::voxel::MeshPart;

fn sample_layers() -> LayerTable {
    let set = TileSet {
        size: 1,
        layers: vec![vec![0; 4], vec![1; 4], vec![1; 4], vec![2; 4]],
        surfaces: vec![],
    };
    dedupe(&set, 2048).table
}

fn vert(pos: [f32; 3], tile: u16) -> ChunkVertex {
    ChunkVertex {
        pos,
        normal: 2,
        u: 0,
        v: 0,
        tile,
        block_light: 0,
        sky_light: 255,
        ao: 0,
        flags: 0,
    }
}

fn quad_part(quads_list: &[([f32; 3], u16)], with_back: bool) -> MeshPart {
    let mut part = MeshPart::default();
    for &(origin, tile) in quads_list {
        let base = part.vertices.len() as u32;
        let [x, y, z] = origin;
        part.vertices.extend([
            vert([x, y, z], tile),
            vert([x + 1.0, y, z], tile),
            vert([x + 1.0, y, z + 1.0], tile),
            vert([x, y, z + 1.0], tile),
        ]);
        part.indices
            .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
        if with_back {
            part.indices
                .extend([base, base + 2, base + 1, base, base + 3, base + 2]);
        }
    }
    part
}

#[test]
fn should_batch_respects_distance_hysteresis_and_chunk_floor() {
    // 近处不合批，保证逐像素不变。
    assert!(!should_batch(0.0, 100, false, true));
    assert!(!should_batch(319.9, 100, false, true));
    assert!(should_batch(320.0, 4, false, true));
    // 迟滞区间内保持原状。
    assert!(should_batch(288.0, 4, true, true));
    assert!(!should_batch(287.9, 4, true, true));
    // 区块太少或超预算不合批。
    assert!(!should_batch(900.0, 3, false, true));
    assert!(!should_batch(900.0, 3, true, true));
    assert!(!should_batch(900.0, 100, false, false));
}

#[test]
fn bake_opaque_shifts_positions_maps_tiles_and_splits_two_sided_quads() {
    let layers = sample_layers();
    let mut part = quad_part(&[([1.0, 2.0, 3.0], 2)], false);
    let back_part = quad_part(&[([4.0, 0.0, 1.0], 3)], true);
    let base = part.vertices.len() as u32;
    part.vertices.extend(back_part.vertices);
    part.indices
        .extend(back_part.indices.into_iter().map(|i| i + base));

    let (front, both) = bake_opaque([2, -1, 3], &part, &layers).expect("valid");
    assert_eq!(front.len(), 4 * VERTEX_BYTES);
    assert_eq!(both.len(), 4 * VERTEX_BYTES);

    let f0 = ChunkVertex::from_bytes(front[..VERTEX_BYTES].try_into().unwrap());
    assert_eq!(f0.pos, [33.0, -14.0, 51.0]);
    // 槽位 2 与槽位 1 同图去重为层 1。
    assert_eq!(f0.tile, 1);

    let b0 = ChunkVertex::from_bytes(both[..VERTEX_BYTES].try_into().unwrap());
    assert_eq!(b0.pos, [36.0, -16.0, 49.0]);
    // 槽位 3 映射到层 2。
    assert_eq!(b0.tile, 2);
}

#[test]
fn merge_plan_collapses_into_one_page_run_and_splits_large_ranges() {
    let plan = merge_plan(3, 100, 1200, 20);
    assert_eq!(plan.runs.len(), 1);
    assert_eq!(plan.draw_calls(true), 1);
    assert_eq!(plan.draw_calls(false), 2);
    assert_eq!(plan.cmds[0].first_instance, 0);
    assert_eq!(plan.cmds[0].base_vertex, 100);
    assert_eq!(plan.cmds[0].index_count, 1200 * 6);
    assert_eq!(plan.cmds[1].base_vertex, 100 + 1200 * 4);
    assert_eq!(plan.cmds[1].index_count, 20 * 12);

    // 超过单条 16 位索引上限时按 MAX_QUADS 拆分，但仍属同一页。
    let big = merge_plan(0, 0, quads::MAX_QUADS + 5, 0);
    assert_eq!(big.runs.len(), 1);
    assert_eq!(big.cmds.len(), 2);
    assert_eq!(big.cmds[0].index_count, quads::MAX_QUADS * 6);
    assert_eq!(big.cmds[1].index_count, 5 * 6);
    assert_eq!(big.cmds[1].base_vertex, (quads::MAX_QUADS * 4) as i32);
}

#[test]
fn batch_sources_tracks_budget_order_and_reset() {
    let layers = sample_layers();
    let mut src = BatchSources::default();
    let p_front = quad_part(&[([0.0, 0.0, 0.0], 1)], false);
    let p_both = quad_part(&[([0.0, 0.0, 0.0], 3)], true);

    src.insert([2, 0, 0], &p_front, &layers);
    src.insert([0, 0, 0], &p_both, &layers);
    assert!(src.is_eligible() && src.is_dirty());
    assert_eq!(src.vertex_count(), 8);

    let (merged, front_quads, both_quads) = src.build_merged();
    assert_eq!((front_quads, both_quads), (1, 1));
    assert_eq!(merged.len(), 8 * VERTEX_BYTES);
    assert!(!src.is_dirty());

    // 替换为空网格时自动扣减顶点。
    src.insert([2, 0, 0], &MeshPart::default(), &layers);
    assert_eq!(src.vertex_count(), 4);

    // 坐标越界会触发预算熔断，清空并标记不可用；清空表后恢复。
    src.insert([MAX_BATCH_COORD as i32 + 1, 0, 0], &p_front, &layers);
    assert!(!src.is_eligible());
    assert_eq!(src.vertex_count(), 0);
    src.remove([0, 0, 0], true);
    assert!(!src.is_over_budget());
    src.insert([0, 0, 0], &p_front, &layers);
    assert!(src.is_eligible());
}

#[test]
fn batch_sources_trips_budget_when_vertices_exceed_limit() {
    let layers = sample_layers();
    let mut src = BatchSources::default();
    let quads_needed = MAX_BATCH_VERTICES / 4 + 1;
    let one = quad_part(&[([0.0, 0.0, 0.0], 1)], false);
    let mut chunk_part = MeshPart::default();
    for _ in 0..quads_needed {
        let base = chunk_part.vertices.len() as u32;
        chunk_part.vertices.extend_from_slice(&one.vertices);
        chunk_part
            .indices
            .extend(one.indices.iter().map(|idx| idx + base));
    }
    src.insert([0, 0, 0], &chunk_part, &layers);
    assert!(!src.is_eligible());
    assert_eq!(src.vertex_count(), 0);
}
