//! 对照网格原来每三层取整个九列的快照，核对上方区块数量和完整光照。

use super::*;
use std::sync::Arc;

const CENTER: ChunkPos = ChunkPos::new(-4_000_000_000, -97, -3_000_000_000);

fn sky_world(gaps: &[ChunkPos], roofs: &[ChunkPos]) -> World {
    let old = Arc::new(LightRows::new(&[0x39; CHUNK_VOLUME]));
    let mut loaded = Vec::new();
    for y in -1..=10 {
        for z in -1..=1 {
            for x in -1..=1 {
                let pos = CENTER.offset([x, y, z]);
                if gaps.contains(&pos) {
                    continue;
                }
                let id = if roofs.contains(&pos) { STONE } else { AIR };
                let chunk = Arc::new(Chunk::filled(id));
                loaded.push(SharedChunk {
                    pos,
                    lit: Some(Arc::clone(&chunk)),
                    chunk,
                    light: Some(Arc::clone(&old)),
                    light_revision: 1,
                    cuts: None,
                    waterlog: None,
                });
            }
        }
    }
    World::from_shared(loaded)
}

fn check(
    world: &World,
    top: Coord,
    pending: &[ChunkPos],
    counts: (usize, usize),
) -> Vec<SharedChunk> {
    let mut parts = world.share_around(CENTER, 1);
    parts.reverse();
    // 主线程已判定要重算，世界上次光照的基线仍在。
    for p in &mut parts {
        if pending.contains(&p.pos) {
            assert!(world.light_settled(p.pos));
            p.lit = None;
        }
    }
    let above: Vec<_> = if parts.iter().all(|p| p.lit.is_some()) {
        Vec::new()
    } else {
        (CENTER.y + 3..=top + 1)
            .step_by(3)
            .flat_map(|y| world.share_around(ChunkPos::new(CENTER.x, y, CENTER.z), 1))
            .collect()
    };
    let cover = world.sky_cover(CENTER, &parts, top);
    assert_eq!((above.len(), cover.chunk_count()), counts, "顶端 {top}");
    let reg = registry();
    let mut original = parts.clone();
    estimate_sky(&mut original, &above, &reg);
    cover.estimate(&mut parts, &reg);
    for (before, after) in original.iter().zip(&parts) {
        assert_eq!(before.light, after.light, "{:?} 顶端 {top}", before.pos);
    }
    parts
}

fn first(parts: &[SharedChunk], pos: ChunkPos) -> u8 {
    let p = parts.iter().find(|p| p.pos == pos).unwrap();
    p.light.as_ref().unwrap()[0]
}

#[test]
fn initial_mesh_with_no_old_light_uses_every_connected_column() {
    let mut world = World::new();
    let mut rng = Rng(241);
    for y in -1..=7 {
        for z in -1..=1 {
            for x in -1..=1 {
                world.insert_chunk(CENTER.offset([x, y, z]), chunk(&mut rng));
            }
        }
    }
    let parts = check(&world, CENTER.y + 7, &[], (54, 54));
    assert!(parts.iter().all(|p| p.light.is_some()));
}

#[test]
fn only_reopened_columns_need_cover_and_each_is_taken_once() {
    let west = CENTER.offset([-1, 0, 0]);
    let world = sky_world(&[], &[west.offset([0, 6, 0])]);
    let top = CENTER.y + 7;
    let lit = check(&world, top, &[], (0, 0));
    assert_eq!(first(&lit, CENTER), 0x39);
    let single = check(&world, top, &[CENTER], (54, 6));
    assert_eq!(first(&single, CENTER), 0xf9);
    let pending = [west, CENTER, CENTER.offset([0, -1, 0])];
    let mixed = check(&world, top, &pending, (54, 12));
    assert_eq!(first(&mixed, west), 0x39);
    assert_eq!(first(&mixed, pending[2]), 0xf9);
}

#[test]
fn a_gap_inside_or_above_the_neighbourhood_resets_sky() {
    let north = CENTER.offset([0, 0, -1]);
    let edge = CENTER.offset([1, 0, 1]);
    let gaps = [north.offset([0, 1, 0]), edge, CENTER.offset([0, 4, 0])];
    let roofs = [north, edge, CENTER].map(|p| p.offset([0, 6, 0]));
    let world = sky_world(&gaps, &roofs);
    let pending = [north, edge.offset([0, -1, 0]), CENTER];
    let parts = check(&world, CENTER.y + 7, &pending, (53, 2));
    for pos in pending {
        assert_eq!(first(&parts, pos), 0xf9);
    }
    // 同列的断层之上也有待估区块时，上方屋顶仍会挡住它。
    let upper = edge.offset([0, 1, 0]);
    let both = check(&world, CENTER.y + 7, &[pending[1], upper], (53, 6));
    assert_eq!(first(&both, upper), 0x39);
    assert_eq!(first(&both, pending[1]), 0xf9);
}

#[test]
fn the_last_group_keeps_all_three_layers_even_above_the_load_limit() {
    let world = sky_world(&[], &[CENTER.offset([0, 7, 0])]);
    for (dy, layers) in [
        (1, 0),
        (2, 3),
        (3, 3),
        (4, 3),
        (5, 6),
        (6, 6),
        (7, 6),
        (8, 9),
    ] {
        let parts = check(&world, CENTER.y + dy, &[CENTER], (9 * layers, layers));
        let expected = if dy >= 5 { 0x39 } else { 0xf9 };
        assert_eq!(first(&parts, CENTER), expected, "顶端偏移 {dy}");
    }
}
