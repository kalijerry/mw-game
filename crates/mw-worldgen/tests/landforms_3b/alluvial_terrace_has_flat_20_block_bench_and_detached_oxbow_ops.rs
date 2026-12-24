//! 从 `landforms_3b` 拆出：`alluvial_terrace_has_flat_20_block_bench_and_detached_oxbow`、`concurrent_and_out_of_order_digest_is_bit_exact`。

use super::*;

#[test]
fn alluvial_terrace_has_flat_20_block_bench_and_detached_oxbow() {
    let (p, gen, provs) = world(42);
    let gc = gen.ctx();
    let ctx = mk_ctx(&gc, &provs);
    let mut best = 0_usize;
    for z in (-1600..=1600).step_by(32) {
        let (mut run, mut prev) = (0_usize, None::<i64>);
        for x in -1600..=1600 {
            let ty = (calm_weight(x, z) > 0
                && allows_alluvial(provs.sample(42, x, z).province)
                && river_sample(42, x, z).abs() >= 16)
                .then(|| terrace_height(river_sample(42, x, z).abs()))
                .flatten();
            match ty {
                Some(h) if prev.is_none_or(|ph| (ph - h).abs() <= 1) => {
                    run += 1;
                    prev = Some(h);
                    best = best.max(run);
                }
                _ => {
                    run = 0;
                    prev = None;
                }
            }
        }
    }
    assert!(best >= 20, "最长平坦阶地仅 {best} 格");
    let cr = &ctx;
    let lake = (-24..=24)
        .flat_map(|z| (-24..=24).filter_map(move |x| oxbow_in_cell(cr, x, z)))
        .next()
        .expect("应找到牛轭湖");
    assert!(CELL_OXBOW == 128 && (5..=8).contains(&lake.width));
    let mut water_cells = 0_usize;
    for dz in -lake.r_outer..=lake.r_outer {
        for dx in -lake.r_outer..=lake.r_outer {
            let (px, pz) = (lake.center.0 + dx, lake.center.1 + dz);
            if lake.contains_water(px, pz) {
                water_cells += 1;
                assert!(river_sample(42, px, pz).abs() >= 18);
            }
        }
    }
    assert!(water_cells >= 20);
    let late = LateBlocks {
        mud: p.dirt,
        hardpan: p.dirt,
        crag: p.stone,
        banded: p.stone,
        cattail: p.decor.flora(Flora::Cattail),
        kelp: p.decor.flora(Flora::Seagrass),
        leaf_pile: p.leaves,
        water_lily: p.decor.flora(Flora::GrassTuft),
        water_weed: p.decor.flora(Flora::Seagrass),
        stalagmite: p.stone,
        stalactite: p.stone,
        cave_moss: p.stone,
        glow_mushroom: p.stone,
        cave_crystal: p.stone,
        boulder: p.stone,
        spire: p.stone,
        arch: p.stone,
    };
    let pos = ChunkPos::new(
        lake.center.0.div_euclid(SIZE) as Coord,
        (SEA_LEVEL - 1).div_euclid(SIZE) as Coord,
        lake.center.1.div_euclid(SIZE) as Coord,
    );
    apply_with_late(&ctx, Some(&late), &mut Slab::new(pos, AIR));
}

#[test]
fn concurrent_and_out_of_order_digest_is_bit_exact() {
    let (p, gen, provs) = world(42);
    let positions = [
        ChunkPos::new(20, 4, -18),
        ChunkPos::new(-31, 4, 24),
        ChunkPos::new(45, 5, 30),
        ChunkPos::new(-16, 3, -42),
    ];
    let run = |g: &WorldGen, pr: &LayeredProvinces, pos: ChunkPos| {
        let gc = g.ctx();
        let ctx = mk_ctx(&gc, pr);
        let mut s = Slab::new(pos, AIR);
        apply_alluvial(&ctx, &mut s);
        apply_volcano(&ctx, &mut s);
        digest(&s.chunk)
    };
    let fwd: Vec<u64> = positions
        .iter()
        .map(|&pos| run(&gen, &provs, pos))
        .collect();
    let mut rev: Vec<u64> = positions
        .iter()
        .rev()
        .map(|&pos| run(&gen, &provs, pos))
        .collect();
    rev.reverse();
    let conc: Vec<u64> = positions
        .iter()
        .map(|&pos| {
            let pal = p.clone();
            thread::spawn(move || {
                run(
                    &WorldGen::standard(42, pal),
                    &LayeredProvinces::default(),
                    pos,
                )
            })
        })
        .collect::<Vec<_>>()
        .into_iter()
        .map(|h| h.join().unwrap())
        .collect();
    assert_eq!(fwd, rev);
    assert_eq!(fwd, conc);
}
