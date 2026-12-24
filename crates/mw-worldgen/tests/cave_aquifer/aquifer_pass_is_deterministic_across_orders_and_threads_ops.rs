//! 从 `cave_aquifer` 拆出：`aquifer_pass_is_deterministic_across_orders_and_threads`、`aquifer_respects_higher_priority_and_seals_precarved_neighbors`。

use super::*;

#[test]
fn aquifer_pass_is_deterministic_across_orders_and_threads() {
    let (seed, sp) = find_aquifer();
    let gen = make_gen(seed);
    let ctx = gen.ctx();
    let p = ctx.palette;
    let pass = AquiferPass::new();
    let blocks = CaveBlocksV2::default();
    let lc = sp.loop_cfg;
    let (bx, by, bz) = (
        lc.x0.div_euclid(SIZE) as Coord - 1,
        lc.h_head.div_euclid(SIZE) as Coord - 1,
        lc.z0.div_euclid(SIZE) as Coord - 1,
    );
    let coords: Vec<ChunkPos> = (0..2)
        .flat_map(|dy| {
            (0..3)
                .flat_map(move |dz| (0..3).map(move |dx| ChunkPos::new(bx + dx, by + dy, bz + dz)))
        })
        .collect();
    let stone_dig = digest(&Slab::new(ChunkPos::new(0, 0, 0), p.stone).chunk);
    let run_one = |pos: ChunkPos| {
        let mut slab = Slab::new(pos, p.stone);
        let (ox, _, oz) = slab.origin();
        let mut mask = CaveMask::empty();
        let zone = ZoneParams::sample(ctx.seed, ox + 8, oz + 8);
        pass.apply_pass(&ctx, zone, &blocks, &mut mask, &mut slab);
        (pos, digest(&slab.chunk))
    };
    let run_seq = |order: &[ChunkPos]| {
        let mut out: Vec<_> = order.iter().copied().map(run_one).collect();
        out.sort_by_key(|(pos, _)| (pos.x, pos.y, pos.z));
        out
    };
    let fwd = run_seq(&coords);
    assert!(
        fwd.iter().any(|&(_, d)| d != stone_dig),
        "all chunks unchanged"
    );
    let mut rev = coords.clone();
    rev.reverse();
    assert_eq!(fwd, run_seq(&rev));
    let mut par: Vec<_> = std::thread::scope(|s| {
        let hs: Vec<_> = coords
            .iter()
            .copied()
            .map(|pos| s.spawn(move || run_one(pos)))
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    par.sort_by_key(|(pos, _)| (pos.x, pos.y, pos.z));
    assert_eq!(fwd, par);
}

#[test]
fn aquifer_respects_higher_priority_and_seals_precarved_neighbors() {
    let (seed, sp) = find_aquifer();
    let gen = make_gen(seed);
    let ctx = gen.ctx();
    let p = ctx.palette;
    let lc = sp.loop_cfg;
    let wp = sp.wander(seed, 0);
    let cx = lc.x0 + (wp * -lc.uz) / 1000;
    let cz = lc.z0 + (wp * lc.ux) / 1000;
    let wy = lc.h_head - sp.radius - 1;
    let pos = ChunkPos::new(
        cx.div_euclid(SIZE) as Coord,
        wy.div_euclid(SIZE) as Coord,
        cz.div_euclid(SIZE) as Coord,
    );
    let mut slab = Slab::new(pos, p.air);
    let (ox, oy, oz) = slab.origin();
    let mut mask = CaveMask::empty();
    slab.set(cx, wy, cz, p.air);
    mask.set_kind(
        (cx - ox) as usize,
        (wy - oy) as usize,
        (cz - oz) as usize,
        mw_worldgen::cave_mask::CaveKind::A1Sinkhole,
    );
    AquiferPass::new().apply_pass(
        &ctx,
        ZoneParams::sample(seed, ox + 8, oz + 8),
        &CaveBlocksV2::default(),
        &mut mask,
        &mut slab,
    );
    assert_eq!(slab.get(cx, wy, cz), Some(p.air));
    for z in oz..oz + SIZE {
        for x in ox..ox + SIZE {
            for y in oy..oy + SIZE {
                if slab.get(x, y, z) == Some(p.water) {
                    for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                        if let Some(nb) = slab.get(x + dx, y, z + dz) {
                            if (x + dx, y, z + dz) != (cx, wy, cz) {
                                assert_ne!(nb, p.air, "precarved neighbor leaked");
                            }
                        }
                    }
                }
            }
        }
    }
}
