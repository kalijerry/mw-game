//! 裂谷与洞穴植物。
mod common;
use common::make;
use mw_world::{coord, BlockPos, ChunkPos, ChunkSource};
use mw_worldgen::caves::CaveStage;

#[test]
fn ravines_are_deep_narrow_and_not_everywhere() {
    let c = CaveStage::default();
    let (mut cols, mut ravine_cols, mut deepest) = (0u32, 0u32, 0i64);
    for x in -150..150i64 {
        for z in -150..150i64 {
            cols += 1;
            let ys: Vec<i64> = (10..100).filter(|&y| c.is_ravine(3, x, y, z)).collect();
            if let (Some(lo), Some(hi)) = (ys.first(), ys.last()) {
                ravine_cols += 1;
                deepest = deepest.max(hi - lo);
            }
        }
    }
    let share = f64::from(ravine_cols) / f64::from(cols);
    assert!((0.01..0.12).contains(&share), "ravine share {share}");
    assert!(deepest > 40, "ravines should run deep: {deepest}");
}

#[test]
fn cave_plants_grow_on_cave_floors_and_some_glow() {
    let g = make(5);
    let d = &g.palette.decor;
    let (mut plants, mut glowing) = (0u32, 0u32);
    for cz in -6..6 {
        for cx in -6..6 {
            for cy in 0..3 {
                let pos = ChunkPos::new(cx, cy, cz);
                let chunk = g.generate(pos);
                for (local, b) in chunk.iter() {
                    if !d.is_flora(b) {
                        continue;
                    }
                    plants += 1;
                    let o = pos.origin();
                    let at = BlockPos::new(
                        o.x + coord(i32::from(local.x)),
                        o.y + coord(i32::from(local.y)),
                        o.z + coord(i32::from(local.z)),
                    );
                    if d.flora(mw_worldgen::decor::Flora::GlowFern) == b
                        || d.flora(mw_worldgen::decor::Flora::SporeBulb) == b
                    {
                        glowing += 1;
                    }
                    assert!(at.y < 49, "cave plant too high at {at:?}");
                }
            }
        }
    }
    assert!(plants > 50, "plants {plants}");
    assert!(glowing > 5, "glowing plants {glowing}");
}

#[test]
fn cached_cave_fields_match_single_cell_sampling() {
    use mw_world::Coord;
    use mw_worldgen::{Slab, Stage};

    let g = make(42);
    let ctx = g.ctx();
    let p = ctx.palette;
    for spacing in [-24, 1, 24] {
        let mut cave = CaveStage::default();
        cave.tunnel_a.spacing = spacing;
        for pos in [
            ChunkPos::new(-3, -1, 5),
            ChunkPos::new(-3, 0, 5),
            ChunkPos::new(-3, 1, 5),
            ChunkPos::new(-3, 2, 5),
            ChunkPos::new(-2, 3, 5),
            ChunkPos::new(-2, 4, 5),
        ] {
            let mut slab = Slab::new(pos, p.stone);
            let origin = pos.origin();
            cave.apply(&ctx, &mut slab);
            for (local, block) in slab.chunk.iter() {
                let x = origin.x + Coord::from(local.x);
                let y = origin.y + Coord::from(local.y);
                let z = origin.z + Coord::from(local.z);
                let h = ctx.height.surface(ctx.seed, x, z);
                let open = (2..=h - 4).contains(&y) && cave.is_cave(ctx.seed, x, y, z);
                assert_eq!(block, if open { p.air } else { p.stone }, "{x} {y} {z}");
            }
        }
    }
}
