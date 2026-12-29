//! `hamlet` 的测试：验证粗档 LOD 轮廓保留与无种子惰性初始化。

use super::*;
use mw_hamlet::{block_at, Cell, CELL, RADIUS};
use mw_world::{
    BlockDef, Chunk, ChunkMesher, ChunkPos, FloodLight, LightEngine, LodMesher, World, AIR,
};
use mw_worldgen::Palette;
use std::collections::BTreeSet;

fn test_registry() -> Registry {
    let mut reg = Registry::new();
    Palette::register(&mut reg).unwrap();
    for name in BLOCKS.into_iter().skip(1) {
        if reg.lookup(name).is_none() {
            reg.register(BlockDef::solid(name, 1)).unwrap();
        }
    }
    reg
}

fn mesh_bounds(
    reg: &Registry,
    cells: &[(BlockPos, mw_world::BlockId)],
    step: i32,
) -> (usize, f32, f32) {
    let own: BTreeSet<ChunkPos> = cells.iter().map(|(p, _)| p.chunk()).collect();
    let mut world = World::new();
    for c in own
        .iter()
        .flat_map(|c| {
            let c = *c;
            (0..27)
                .map(move |i| ChunkPos::new(c.x + i % 3 - 1, c.y + i / 3 % 3 - 1, c.z + i / 9 - 1))
        })
        .collect::<BTreeSet<_>>()
    {
        world.insert_chunk(c, Chunk::filled(AIR));
    }
    for &(p, id) in cells {
        world.set_block_with(p, id, reg);
    }
    FloodLight.update(&mut world, reg);
    let mesher = LodMesher::new(step);
    let (mut quads, mut min_y, mut max_y) = (0usize, f32::INFINITY, f32::NEG_INFINITY);
    for c in own {
        let m = mesher.mesh(&world, reg, c);
        let oy = c.origin().y as f32;
        for part in [&m.opaque, &m.translucent] {
            quads += part.indices.len() / 6;
            for v in &part.vertices {
                let y = oy + v.pos[1];
                min_y = min_y.min(y);
                max_y = max_y.max(y);
            }
        }
    }
    (quads, min_y, max_y)
}

#[test]
fn silhouette_survives_coarse_lod_and_stays_in_site_bounds() {
    let reg = test_registry();
    let terrain = LayeredTerrain::default();
    let r = 3 * CELL;
    let site = sites_in(2026, &terrain, [-r, -r], [r, r])[0];
    let cells = hamlet_cells(&site, &reg);
    assert!(!cells.is_empty());
    for (p, id) in &cells {
        assert!((p.x - site.x).abs() <= RADIUS);
        assert!((p.z - site.z).abs() <= RADIUS);
        assert!((site.y - 3..=site.y + 5).contains(&p.y));
        assert_ne!(*id, AIR);
    }
    let ids: Vec<_> = BLOCKS.iter().map(|n| reg.lookup(n)).collect();
    let mut real_cells = Vec::new();
    for dy in -3..=5 {
        for dz in -RADIUS..=RADIUS {
            for dx in -RADIUS..=RADIUS {
                let (x, y, z) = (site.x + dx, site.y + dy, site.z + dz);
                if let Some(c) = block_at(&site, x, y, z) {
                    if c != Cell::Air {
                        real_cells.push((BlockPos::new(x, y, z), ids[c as usize].unwrap()));
                    }
                }
            }
        }
    }
    let (q1, _, max1) = mesh_bounds(&reg, &real_cells, 1);
    let (q2, _, max2) = mesh_bounds(&reg, &cells, 2);
    let (q4, _, max4) = mesh_bounds(&reg, &cells, 4);
    assert!(q1 > 0 && q2 > 0 && q4 > 0);
    // 屋顶高度在 step=2 与 step=4 下仍能明显高出地面（s.y + 1）。
    assert!(
        max2 >= (site.y + 5) as f32,
        "step=2 max_y={max2} vs real={max1}"
    );
    assert!(
        max4 >= (site.y + 5) as f32,
        "step=4 max_y={max4} vs real={max1}"
    );
    assert!(
        (max2 - max1).abs() <= 2.0,
        "step=2 max_y={max2} vs real={max1}"
    );
}

#[test]
fn none_seed_does_not_initialize_hamlet_landmarks() {
    let mut hl = HamletLandmarks::default();
    assert!(hl.landmarks.is_none());
    assert_eq!(hl.reach(DVec3::ZERO, 512.0), 0.0);
    assert!(hl.withdraw().is_empty());
}
