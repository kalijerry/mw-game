//! 地下洞穴 `5c`（A8/A9）入口、盐丘池体/围堰保护位与热过渡壳回归测试。

use mw_world::{ChunkPos, Coord, Registry};
use mw_worldgen::access::{ChunkAccess, Slab, SIZE};
use mw_worldgen::cave_geode::{apply_a8, geode_for_node, GeodeKind};
use mw_worldgen::cave_graph::{region_nodes, CaveNode};
use mw_worldgen::cave_mask::{CaveKind, CaveMask};
use mw_worldgen::cave_thermal::{apply_a9, thermal_for_node};
use mw_worldgen::v2_dispatch::CaveBlocksV2;
use mw_worldgen::{Palette, WorldGen};

fn make_gen(seed: i64) -> WorldGen {
    let mut reg = Registry::new();
    WorldGen::standard(seed, Palette::register(&mut reg).unwrap())
}

fn cpos(x: i64, y: i64, z: i64) -> ChunkPos {
    ChunkPos::new(
        x.div_euclid(SIZE) as Coord,
        y.div_euclid(SIZE) as Coord,
        z.div_euclid(SIZE) as Coord,
    )
}

fn find_inst<T>(f: impl Fn(i64, &WorldGen, &CaveNode) -> Option<T>) -> (i64, T) {
    for seed in [42, 2026, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10] {
        let g = make_gen(seed);
        for rz in -10..=10 {
            for rx in -10..=10 {
                for n in region_nodes(seed, rx, rz) {
                    if let Some(v) = f(seed, &g, &n) {
                        return (seed, v);
                    }
                }
            }
        }
    }
    panic!("instance not found");
}

fn set_flag(
    slab: &mut Slab,
    mask: &mut CaveMask,
    (x, y, z): (i64, i64, i64),
    blk: mw_world::BlockId,
    flag: u8,
) {
    let (ox, oy, oz) = slab.origin();
    slab.set(x, y, z, blk);
    mask.add_flags(
        (x - ox) as usize,
        (y - oy) as usize,
        (z - oz) as usize,
        flag,
    );
}

#[test]
fn geode_door_and_salt_pool_respect_protection_and_thermal_shell() {
    let bl = CaveBlocksV2::default();
    let (gseed, (gch, (ux, uz), r)) = find_inst(|s, g, n| {
        let ch = geode_for_node(s, n)?;
        let (cx, cy, cz) = ch.center;
        let ok = g.ctx().height.surface(s, cx, cz) >= cy + 28;
        match ch.kind {
            GeodeKind::Geode {
                door: Some(d),
                inner: (r, _),
                ..
            } if ok => Some((ch, d, r)),
            _ => None,
        }
    });
    let gen = make_gen(gseed);
    let (ctx, p) = (gen.ctx(), gen.ctx().palette);
    let dpt = (
        gch.center.0 + ux * (r + 1),
        gch.center.1,
        gch.center.2 + uz * (r + 1),
    );
    let mut slab = Slab::new(cpos(dpt.0, dpt.1, dpt.2), p.stone);
    let mut mask = CaveMask::empty();
    set_flag(
        &mut slab,
        &mut mask,
        dpt,
        p.decor.limestone,
        CaveMask::FLAG_PROTECT,
    );
    apply_a8(&ctx, &bl, &mut mask, &mut slab);
    assert_eq!(slab.get(dpt.0, dpt.1, dpt.2), Some(p.decor.limestone));

    let (sseed, sch) = find_inst(|s, g, n| {
        let ch = geode_for_node(s, n)?;
        let (cx, cy, cz) = ch.center;
        (matches!(ch.kind, GeodeKind::SaltDome { .. })
            && g.ctx().height.surface(s, cx, cz) >= cy + 28)
            .then_some(ch)
    });
    let sgen = make_gen(sseed);
    let spt = (sch.center.0, sch.center.1 - 1, sch.center.2);
    let mut sslab = Slab::new(cpos(spt.0, spt.1, spt.2), p.stone);
    let mut smask = CaveMask::empty();
    set_flag(
        &mut sslab,
        &mut smask,
        spt,
        p.decor.sandstone,
        CaveMask::FLAG_PROTECT,
    );
    apply_a8(&sgen.ctx(), &bl, &mut smask, &mut sslab);
    assert_eq!(sslab.get(spt.0, spt.1, spt.2), Some(p.decor.sandstone));

    let fpt = (sch.center.0, sch.center.1 - 2, sch.center.2);
    let (mut fslab, mut fmask) = (
        Slab::new(cpos(fpt.0, fpt.1, fpt.2), p.stone),
        CaveMask::empty(),
    );
    let (fox, foy, foz) = fslab.origin();
    set_flag(&mut fslab, &mut fmask, fpt, p.water, CaveMask::FLAG_FLOODED);
    fmask.set_kind(
        (fpt.0 - fox) as usize,
        (fpt.1 - foy) as usize,
        (fpt.2 - foz) as usize,
        CaveKind::A7Aquifer,
    );
    apply_a8(&sgen.ctx(), &bl, &mut fmask, &mut fslab);
    assert_eq!(fslab.get(fpt.0, fpt.1, fpt.2), Some(p.water));

    let (tseed, tc) = find_inst(|s, g, n| {
        let tc = thermal_for_node(s, n)?;
        let (cx, fy, cz) = tc.center;
        (g.ctx().height.surface(s, cx, cz) >= fy + tc.dims.2 + 8).then_some(tc)
    });
    assert!((2..=4).contains(&tc.shell));
    let tgen = make_gen(tseed);
    let tctx = tgen.ctx();
    let ((tx, fy, tz), pad) = (tc.center, tc.dims.1 + tc.shell + 2);
    let (mut found_basalt, mut found_deep) = (false, false);
    for dz in -pad..=pad {
        for dx in -pad..=pad {
            let (x, z) = (tx + dx, tz + dz);
            let (s, perp) = tc.project(x, z);
            if s != 0 || tc.in_arch(perp, fy, 0) {
                continue;
            }
            let mut tslab = Slab::new(cpos(x, fy, z), p.stone);
            apply_a9(&tctx, &bl, &mut CaveMask::empty(), &mut tslab);
            if tc.in_arch(perp, fy, 1) {
                found_basalt |= tslab.get(x, fy, z) == Some(p.lava.basalt);
            } else if tc.in_arch(perp, fy, tc.shell) && !tc.in_arch(perp, fy, tc.shell - 1) {
                found_deep |= tslab.get(x, fy, z) == Some(p.decor.deep_stone);
            }
        }
    }
    assert!(
        found_basalt && found_deep,
        "basalt={found_basalt} deep={found_deep}"
    );
}

#[test]
fn salt_dome_pool_rim_respects_flooded_aquifer() {
    let bl = CaveBlocksV2::default();
    let (sseed, (sch, pool_r)) = find_inst(|s, g, n| {
        let ch = geode_for_node(s, n)?;
        let (cx, cy, cz) = ch.center;
        if g.ctx().height.surface(s, cx, cz) < cy + 28 {
            return None;
        }
        match ch.kind {
            GeodeKind::SaltDome { radii: (rx, _, rz) } => Some((ch, rx.min(rz) / 3)),
            GeodeKind::Geode { .. } => None,
        }
    });
    let sgen = make_gen(sseed);
    let (sctx, p) = (sgen.ctx(), sgen.ctx().palette);
    let rpt = (sch.center.0 + pool_r + 1, sch.center.1 - 1, sch.center.2);

    let mut base = Slab::new(cpos(rpt.0, rpt.1, rpt.2), p.stone);
    apply_a8(&sctx, &bl, &mut CaveMask::empty(), &mut base);
    assert_eq!(base.get(rpt.0, rpt.1, rpt.2), Some(p.decor.limestone));

    let (mut rslab, mut rmask) = (
        Slab::new(cpos(rpt.0, rpt.1, rpt.2), p.stone),
        CaveMask::empty(),
    );
    let (rox, roy, roz) = rslab.origin();
    set_flag(&mut rslab, &mut rmask, rpt, p.water, CaveMask::FLAG_FLOODED);
    rmask.set_kind(
        (rpt.0 - rox) as usize,
        (rpt.1 - roy) as usize,
        (rpt.2 - roz) as usize,
        CaveKind::A7Aquifer,
    );
    apply_a8(&sctx, &bl, &mut rmask, &mut rslab);
    assert_eq!(rslab.get(rpt.0, rpt.1, rpt.2), Some(p.water));
}
