//! 生成阶段的垂直边界、查询次数和跨缝一致性。

mod common;
use common::{make, ScopedDispatch};
use mw_world::{ChunkPos, Coord, AIR};
use mw_worldgen::climate::{Biome, ClimateSource};
use mw_worldgen::stages::TerrainStage;
use mw_worldgen::terrain::HeightSource;
use mw_worldgen::trees::{tree_at, TreeStage};
use mw_worldgen::{ChunkAccess, Slab, Stage};
use std::sync::atomic::{AtomicUsize, Ordering};

struct Flat(Coord);

impl HeightSource for Flat {
    fn surface(&self, _: i64, _: Coord, _: Coord) -> Coord {
        self.0
    }
}

struct Climate(Biome, AtomicUsize);

impl ClimateSource for Climate {
    fn tiers(&self, _: i64, _: Coord, _: Coord) -> (usize, usize) {
        unreachable!()
    }

    fn node_spacing(&self) -> Coord {
        1
    }

    fn biome(&self, _: i64, _: Coord, _: Coord) -> Biome {
        self.1.fetch_add(1, Ordering::Relaxed);
        self.0
    }
}

#[test]
fn outside_tree_band_skips_even_the_first_climate_lookup() {
    let g = make(0);
    let climate = Climate(Biome::Tundra, AtomicUsize::new(0));
    let mut ctx = g.ctx();
    ctx.climate = &climate;
    ctx.height = &Flat(61);
    // 旧路径逐列调用 tree_at。此处水下无候选通过，不会触发邻树让位。
    for z in -4..20 {
        for x in -20..4 {
            assert!(tree_at(&ctx, x, z).is_none());
        }
    }
    let baseline = climate.1.swap(0, Ordering::Relaxed);
    assert_eq!(baseline, 77);
    for cy in [-1, 0, 2, 3, 10, 11, 12] {
        let mut slab = Slab::new(ChunkPos::new(-1, cy, 0), AIR);
        TreeStage.apply(&ctx, &mut slab);
        let expected = if (3..=10).contains(&cy) { baseline } else { 0 };
        assert_eq!(climate.1.swap(0, Ordering::Relaxed), expected);
        assert_eq!(slab.chunk.revision(), 0);
    }
}

#[test]
fn custom_surface_keeps_the_tallest_crown_and_wide_trunk() {
    let g = make(2);
    let climate = Climate(Biome::Redwood, AtomicUsize::new(0));
    for (h, y) in [(64, 63), (149, 174)] {
        let height = Flat(h);
        let mut ctx = g.ctx();
        ctx.climate = &climate;
        ctx.height = &height;
        let mut slab = Slab::new(ChunkPos::new(0, y / 16, 0), AIR);
        TreeStage.apply(&ctx, &mut slab);
        assert!(slab.get(3, y, 14).is_some_and(|b| b != AIR));
    }
}

#[test]
fn shuffled_parallel_columns_match_every_cell_and_revision() {
    for (h, biome) in [
        (61, Biome::Tundra),
        (62, Biome::Wetland),
        (64, Biome::Rainforest),
        (149, Biome::Redwood),
        (150, Biome::Redwood),
        (201, Biome::Highland),
    ] {
        let build = || {
            let mut g = make(0);
            g.height = Box::new(Flat(h));
            g.climate = Box::new(Climate(biome, AtomicUsize::new(0)));
            g.stages = vec![Box::new(TerrainStage), Box::new(TreeStage)];
            g
        };
        let positions: Vec<_> = (-1..=12)
            .flat_map(|y| [-1, 0].map(|x| ChunkPos::new(x, y, 0)))
            .collect();
        let serial = build();
        let reference = serial.chunks_with(&positions, &ScopedDispatch(1));
        let order: Vec<_> = (0..positions.len())
            .map(|i| i * 9 % positions.len())
            .collect();
        let shuffled: Vec<_> = order.iter().map(|&i| positions[i]).collect();
        let parallel = build().chunks_with(&shuffled, &ScopedDispatch(3));
        let palette = &serial.palette;
        let contains = |id| parallel.iter().any(|c| c.iter().any(|(_, b)| b == id));
        if biome == Biome::Tundra {
            assert!(contains(palette.decor.ice));
        }
        if biome == Biome::Rainforest {
            assert!(contains(
                palette.decor.flora(mw_worldgen::decor::Flora::Vine)
            ));
        }
        for (chunk, i) in parallel.iter().zip(order) {
            let original = &reference[i];
            assert_eq!(chunk.revision(), original.revision());
            assert!(chunk.iter().eq(original.iter()));
        }
    }
}
