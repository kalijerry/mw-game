//! 用完整 5×5×5 快照对照专用光照快照的取光范围、编辑基线和写回校验。

use crate::light::incremental::changed_cells;
use crate::{
    apply_region, compute_region, BlockDef, Chunk, ChunkPos, Face, LocalPos, RegionLight, Registry,
    World, AIR, CHUNK_VOLUME,
};

const CENTER: ChunkPos = ChunkPos::new(4_000_000_000, -3, -3_000_000_000);

fn compare(world: &World, registry: &Registry) -> RegionLight {
    let full = World::from_shared(world.share_around(CENTER, 2));
    let expected = compute_region(&full, registry, CENTER);
    let actual = world.snapshot_light(CENTER).compute(registry);
    assert_eq!(actual.revisions, expected.revisions);
    assert_eq!(actual.levels, expected.levels);
    actual
}

#[test]
fn full_cube_keeps_only_the_inner_volume_and_six_outer_faces() {
    let mut world = World::new();
    for dy in -2..=2 {
        for dz in -2..=2 {
            for dx in -2..=2 {
                let pos = CENTER.offset([dx, dy, dz]);
                world.insert_chunk(pos, Chunk::default());
                if [dx, dy, dz].iter().any(|d| d.abs() == 2) {
                    world.set_light_chunk(pos, Box::new([15; CHUNK_VOLUME]));
                }
            }
        }
    }
    let snapshot = world.snapshot_light(CENTER);
    assert_eq!(snapshot.inner.len(), 27);
    assert_eq!(snapshot.boundary.len(), 54);
    let mini = snapshot.into_world();
    assert_eq!(mini.loaded_count(), 81);
    for pos in world.loaded() {
        let axes = [pos.x - CENTER.x, pos.y - CENTER.y, pos.z - CENTER.z];
        let outer = axes.iter().filter(|d| d.abs() == 2).count();
        assert_eq!(mini.is_loaded(pos), outer <= 1, "{pos:?}");
    }

    let region = compare(&world, &Registry::new());
    // 六个外表面的中央各取一格，只能从正对的邻块拿到亮度 14。
    for (n, x, y, z) in [
        (12usize, 0, 8, 8),
        (14, 15, 8, 8),
        (4, 8, 0, 8),
        (22, 8, 15, 8),
        (10, 8, 8, 0),
        (16, 8, 8, 15),
    ] {
        let i = LocalPos::new(x, y, z).index();
        assert_eq!(region.levels[n].as_ref().unwrap()[i], 14);
    }
}

#[test]
fn a_missing_roof_gives_sky_but_an_unlit_loaded_roof_does_not() {
    let mut world = World::new();
    let registry = Registry::new();
    let corner = CENTER.offset([1, 1, 1]);
    let roof = corner.neighbor(Face::PosY);
    world.insert_chunk(CENTER, Chunk::default());
    world.insert_chunk(corner, Chunk::default());
    let top = LocalPos::new(8, 15, 8).index();
    let sky = compare(&world, &registry);
    assert_eq!(sky.levels[26].as_ref().unwrap()[top], 0xf0);
    world.insert_chunk(roof, Chunk::default());
    let dark = compare(&world, &registry);
    assert_eq!(dark.levels[26].as_ref().unwrap()[top], 0);
}

#[test]
fn incremental_edit_at_the_outer_face_reads_the_adjacent_light() {
    let mut world = World::new();
    let mut registry = Registry::new();
    let stone = registry.register(BlockDef::solid("base:stone", 1)).unwrap();
    let corner = CENTER.offset([1, 1, 1]);
    for p in [CENTER, corner] {
        world.insert_chunk(p, Chunk::filled(stone));
        world.set_light_chunk(p, Box::new([0; CHUNK_VOLUME]));
        world.refresh_lit(p, true);
    }
    let roof = corner.neighbor(Face::PosY);
    world.insert_chunk(roof, Chunk::default());
    world.set_light_chunk(roof, Box::new([0xfc; CHUNK_VOLUME]));
    let hole = corner.origin().offset([8, 15, 8]);
    world.set_block(hole, AIR);

    // 丢失基线会退回整区泛洪，单看最终亮度发现不了这种退化。
    let mini = world.snapshot_light(CENTER).into_world();
    let loaded = std::array::from_fn(|n| n == 13 || n == 26);
    let edits = changed_cells(&mini, &registry, CENTER.offset([-1; 3]), &loaded);
    assert_eq!(edits.unwrap().len(), 1);
    let region = compare(&world, &registry);
    assert_eq!(
        region.levels[26].as_ref().unwrap()[hole.local().index()],
        0xfb
    );
}

#[test]
fn editing_a_neighbor_after_capture_rejects_the_whole_result() {
    let mut world = World::new();
    let mut registry = Registry::new();
    let stone = registry.register(BlockDef::solid("base:stone", 1)).unwrap();
    let side = CENTER.neighbor(Face::NegX);
    world.insert_chunk(CENTER, Chunk::default());
    world.insert_chunk(side, Chunk::default());
    let full = World::from_shared(world.share_around(CENTER, 2));
    let snapshot = world.snapshot_light(CENTER);
    world.set_block(side.origin(), stone);
    let _ = world.take_light_dirty();

    let expected = compute_region(&full, &registry, CENTER);
    let region = snapshot.compute(&registry);
    assert_eq!(region.revisions, expected.revisions);
    assert_eq!(region.levels, expected.levels);
    assert!(region.levels[13].is_some());
    assert!(apply_region(&mut world, CENTER, region).is_empty());
    assert!(world.light_dirty(CENTER));
    assert!(world.light_chunk(CENTER).is_none());
}
