//! 从 `villages` 拆出：`village_multi_chunk_order_independence_and_no_hamlet_stage`、`tier_1a_hit_chunk_perf_meets_budget`。

use super::*;

#[test]
fn village_multi_chunk_order_independence_and_no_hamlet_stage() {
    let (reg, palette, _) = test_palette();
    let seed = 2026;
    let wg = dress_frontier(WorldGen::standard(seed, palette), FRONTIER_PRESET, |n| {
        reg.lookup(n)
    });
    let names = wg.stage_names();
    assert!(names.contains(&"sites"));
    assert!(!names.contains(&"hamlets"), "frontier 不得同时挂载 hamlets");

    let height = LayeredTerrain::default();
    let climate = LatticeClimate::default();
    let ex = ExclusionSet::empty();
    let ctx = PlanCtx {
        seed,
        height: &height,
        climate: &climate,
        exclusions: &ex,
    };
    let v = (-6..=6)
        .flat_map(|cz| (-6..=6).map(move |cx| (cx, cz)))
        .find_map(|(cx, cz)| site_in_cell(&ctx, Tier::Village, cx, cz))
        .expect("需找到至少一座村庄");
    let cx0 = v.anchor[0].div_euclid(16) as i32 - 3;
    let cz0 = v.anchor[2].div_euclid(16) as i32 - 3;
    let cy0 = (v.anchor[1].div_euclid(16) as i32).max(1);
    let mut chunks = Vec::new();
    for dz in 0..8 {
        for dx in 0..8 {
            chunks.push(ChunkPos::new(coord(cx0 + dx), coord(cy0), coord(cz0 + dz)));
        }
    }
    let render = |list: &[ChunkPos]| -> BTreeMap<(Coord, Coord, Coord), u64> {
        list.iter()
            .map(|&p| ((p.x, p.y, p.z), digest(&wg.chunk(p))))
            .collect()
    };
    let fwd = render(&chunks);
    chunks.reverse();
    let rev = render(&chunks);
    chunks.sort_by_key(|p| hash2(seed, 0x58, p.x, p.z));
    let shuf = render(&chunks);
    assert_eq!(fwd, rev);
    assert_eq!(fwd, shuf);
}

#[test]
fn tier_1a_hit_chunk_perf_meets_budget() {
    let (_, palette, bp) = test_palette();
    let seed = 2026;
    let stage = SiteStage::new(bp, ExclusionSet::empty());
    let wg = WorldGen::standard(seed, palette);
    let height = LayeredTerrain::default();
    let climate = LatticeClimate::default();
    let ctx = GenCtx {
        seed,
        palette: &wg.palette,
        height: &height,
        climate: &climate,
        deposits: &*wg.deposits,
    };
    let pctx = PlanCtx {
        seed,
        height: &height,
        climate: &climate,
        exclusions: &ExclusionSet::empty(),
    };
    let v = (-6..=6)
        .flat_map(|cz| (-6..=6).map(move |cx| (cx, cz)))
        .find_map(|(cx, cz)| site_in_cell(&pctx, Tier::Village, cx, cz))
        .expect("需找到至少一座村庄");
    let cx = v.anchor[0].div_euclid(16) as i32;
    let cy = v.anchor[1].div_euclid(16) as i32;
    let cz = v.anchor[2].div_euclid(16) as i32;
    let mut warm = Slab::new(
        ChunkPos::new(coord(cx), coord(cy), coord(cz)),
        mw_world::AIR,
    );
    stage.apply(&ctx, &mut warm);

    let mut samples = Vec::with_capacity(200);
    for dx in -2..=2 {
        for dz in -2..=2 {
            for _ in 0..8 {
                let mut slab = Slab::new(
                    ChunkPos::new(coord(cx + dx), coord(cy), coord(cz + dz)),
                    mw_world::AIR,
                );
                let t0 = Instant::now();
                stage.apply(&ctx, &mut slab);
                samples.push(t0.elapsed().as_nanos());
            }
        }
    }
    let med_us = percentile(&mut samples.clone(), 1, 2) / 1000;
    let p99_us = percentile(&mut samples, 99, 100) / 1000;
    eprintln!("tier 1A hit-chunk perf: med={med_us}us p99={p99_us}us");
    if cfg!(not(debug_assertions)) {
        assert!(med_us <= 800, "release 中位耗时超标: {med_us}us > 800us");
        assert!(p99_us <= 2500, "release p99 耗时超标: {p99_us}us > 2500us");
    }
}
