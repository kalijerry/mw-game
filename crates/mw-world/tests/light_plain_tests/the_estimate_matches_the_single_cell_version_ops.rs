//! 从 `light_plain_tests` 拆出：`the_estimate_matches_the_single_cell_version`、`wrong`、`replacing_a_lamp_chunk_with_air_clears_the_neighbours_lamplight` 等。

use super::*;

/// 整块估算与逐格往上找的 [`World::light_or_sky`] 一致，列里缺区块、部分算过光照时也一样。
#[test]
fn the_estimate_matches_the_single_cell_version() {
    let reg = registry();
    for seed in 1..=12 {
        let mut rng = Rng(seed * 15_485_863);
        let mut w = World::new();
        let mut fill = |w: &mut World, share: u32| {
            for i in 0..54 {
                let p = ChunkPos::new(i % 3, i / 9, i / 3 % 3);
                if !w.is_loaded(p) && rng.below(100) < share {
                    w.insert_chunk(p, chunk(&mut rng));
                }
            }
        };
        fill(&mut w, 40);
        FloodLight.update(&mut w, &reg);
        fill(&mut w, 70);
        let mut parts = w.share_around(ChunkPos::new(1, 1, 1), 1);
        let above = w.share_around(ChunkPos::new(1, 4, 1), 1);
        estimate_sky(&mut parts, &above, &reg);
        for part in &parts {
            let guess = part.light.as_deref().expect("都有光照");
            for (i, &g) in guess.iter().enumerate() {
                let at = part.pos.origin().offset([
                    (i % 16) as i32,
                    (i / 256) as i32,
                    (i / 16 % 16) as i32,
                ]);
                let one = w.light_or_sky(at, &reg);
                assert_eq!((g >> 4, g & 15), (one.sky, one.block), "{seed} {at:?}");
            }
        }
    }
}

/// 与整区泛洪不同的区块。
pub(super) fn wrong(w: &World, reg: &Registry) -> Vec<ChunkPos> {
    let mut full = World::new();
    for p in w.loaded() {
        full.insert_chunk(p, w.chunk(p).unwrap().clone());
    }
    FloodLight.update(&mut full, reg);
    w.loaded()
        .filter(|p| w.light_chunk(*p) != full.light_chunk(*p))
        .collect()
}

#[test]
fn replacing_a_lamp_chunk_with_air_clears_the_neighbours_lamplight() {
    let (reg, mut rng, mut w) = (registry(), Rng(5), World::new());
    let mut lamp = Chunk::filled(AIR);
    lamp.set(LocalPos::new(15, 8, 8), LAMP);
    w.insert_chunk(ChunkPos::new(0, 0, 0), lamp);
    w.insert_chunk(ChunkPos::new(1, 0, 0), Chunk::filled(AIR));
    settle(&mut w, &reg, &mut rng);
    w.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    settle(&mut w, &reg, &mut rng);
    assert_eq!(wrong(&w, &reg), []);
}

#[test]
fn removing_a_roof_and_a_lamp_together_leaves_no_residue() {
    let (reg, mut rng, mut w) = (registry(), Rng(5), World::new());
    let (lamp, roof) = (ChunkPos::new(-1, 0, 0), ChunkPos::new(0, 2, 0));
    let open = ChunkPos::new(0, 0, 0);
    for i in 0..48 {
        let p = ChunkPos::new(i % 4 - 2, i / 16, i / 4 % 4 - 1);
        let solid = p == ChunkPos::new(-1, 0, 1);
        let mut c = Chunk::filled(if solid { STONE } else { AIR });
        if p == roof {
            for i in 0..256 {
                c.set(LocalPos::from_index(5 * 256 + i), STONE);
            }
        }
        if p == lamp {
            c.set(LocalPos::new(15, 8, 15), LAMP);
        }
        w.insert_chunk(p, c);
    }
    settle(&mut w, &reg, &mut rng);
    for i in 0..256 {
        w.set_block_with(roof.origin().offset([i % 16, 5, i / 16]), AIR, &reg);
    }
    w.set_block_with(lamp.origin().offset([15, 8, 15]), AIR, &reg);
    w.take_light_dirty();
    let region = compute_region(&w, &reg, roof);
    apply_region(&mut w, roof, region);
    let rest = w.take_light_dirty();
    assert_eq!(w.settle_plain_light(open, &reg), PlainLight::No);
    for p in [open, lamp] {
        let region = compute_region(&w, &reg, p);
        apply_region(&mut w, p, region);
    }
    rest.into_iter().for_each(|p| w.mark_light_dirty(p));
    settle(&mut w, &reg, &mut rng);
    assert_eq!(wrong(&w, &reg), []);
}
