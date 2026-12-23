//! `#3158` 地下洞穴 `5a`–`5c` 跨区块邻水判定、掩码优先级、过渡带与保护位回归测试。

use mw_world::{ChunkPos, Coord, Registry};
use mw_worldgen::access::{ChunkAccess, Slab, SIZE};
use mw_worldgen::cave_basalt::{tube_for_node, BasaltLavaPass, BasaltTube, SALT_A6_LEDGE};
use mw_worldgen::cave_geode::{apply_a8, geode_for_node, GeodeKind};
use mw_worldgen::cave_graph::{region_nodes, CaveNode};
use mw_worldgen::cave_mask::{CaveKind, CaveMask};
use mw_worldgen::cave_thermal::{apply_a9, thermal_for_node};
use mw_worldgen::cave_zones::ZoneParams;
use mw_worldgen::hash::{below, hash3_versioned};
use mw_worldgen::lava_v2::{column_eligible, fill_local_lava, LavaV2Config};
use mw_worldgen::terrain::HeightSource;
use mw_worldgen::v2_dispatch::{CaveBlocksV2, CavePass};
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

struct LowNeighborHeight {
    low: (i64, i64),
    low_y: i64,
}

impl HeightSource for LowNeighborHeight {
    fn surface(&self, _seed: i64, x: i64, z: i64) -> i64 {
        if (x, z) == self.low {
            self.low_y
        } else {
            64
        }
    }
}

#[test]
fn lava_v2_lines_column_next_to_lower_surface_in_neighbor_chunk() {
    let cfg = LavaV2Config::default();
    let mut target = None;
    'search: for seed in [42, 2026, 1, 2, 3, 4, 5, 6] {
        for gz in -16..=16_i64 {
            for gx in -16..=16_i64 {
                let (x, z) = (gx * 64 + 32, gz * 64 + 32);
                let ok = [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)]
                    .iter()
                    .all(|&(dx, dz)| column_eligible(seed, cfg, x + dx, z + dz).is_some());
                if ok {
                    target = Some((seed, x, z));
                    break 'search;
                }
            }
        }
    }
    let (seed, x, z) = target.expect("interior eligible lava column");
    let mut gen = make_gen(seed);
    gen.height = Box::new(LowNeighborHeight {
        low: (x + 1, z),
        low_y: 2,
    });
    let (ctx, p) = (gen.ctx(), gen.ctx().palette);
    let mut slab = Slab::new(cpos(x, 4, z), p.air);
    fill_local_lava(&ctx, cfg, &mut CaveMask::empty(), &mut slab);
    assert_eq!(slab.get(x, 4, z), Some(p.lava.basalt));

    let mut gen_hi = make_gen(seed);
    gen_hi.height = Box::new(LowNeighborHeight {
        low: (999_999, 999_999),
        low_y: 2,
    });
    let mut slab_hi = Slab::new(cpos(x, 4, z), p.air);
    fill_local_lava(&gen_hi.ctx(), cfg, &mut CaveMask::empty(), &mut slab_hi);
    assert_eq!(slab_hi.get(x, 4, z), Some(p.lava.source));
}

#[test]
fn basalt_put_respects_protected_flags_and_unsigned_higher_priority() {
    let cfg = LavaV2Config::default();
    let (seed, t) = find_inst(|s, g, n| {
        let t = tube_for_node(s, n, cfg)?;
        let (cx, fy, cz) = t.center;
        (t.dims.1 >= 8
            && g.ctx().height.surface(s, cx, cz) >= fy + t.dims.2 + 6
            && ZoneParams::sample(s, cx, cz).heat >= cfg.heat_threshold)
            .then_some(t)
    });
    let gen = make_gen(seed);
    let (ctx, p) = (gen.ctx(), gen.ctx().palette);
    let ((cx0, fy, cz0), (len, hw, _, rec)) = (t.center, t.dims);
    let (tbot, pass, bl) = (fy - rec - 2, BasaltLavaPass::new(), CaveBlocksV2::default());
    let zone = ZoneParams::sample(seed, cx0, cz0);
    let mut slab = Slab::new(cpos(cx0, tbot - 1, cz0), p.stone);
    let mut mask = CaveMask::empty();
    set_flag(
        &mut slab,
        &mut mask,
        (cx0, tbot - 1, cz0),
        p.decor.limestone,
        CaveMask::FLAG_PROTECT,
    );
    pass.apply_pass(&ctx, zone, &bl, &mut mask, &mut slab);
    assert_eq!(slab.get(cx0, tbot - 1, cz0), Some(p.decor.limestone));

    let pad = len / 2 + hw + 2;
    let (mut ledge_pt, mut pillar_pt) = (None, None);
    for dz in -pad..=pad {
        for dx in -pad..=pad {
            let (x, z) = (cx0 + dx, cz0 + dz);
            let (s, perp) = t.project(x, z);
            if s.abs() > len / 2 || perp.abs() > hw || perp == 0 {
                continue;
            }
            if ledge_pt.is_none()
                && t.in_arch(perp, fy + 3)
                && !t.in_arch(perp + perp.signum(), fy + 3)
                && below(hash3_versioned(2, seed, SALT_A6_LEDGE, x, fy + 3, z), 100) < 80
            {
                ledge_pt = Some((x, fy + 3, z));
            }
            if pillar_pt.is_none()
                && BasaltTube::hex_cell(x, z).0
                && perp.abs() >= hw / 3 + 5
                && t.in_arch(perp, fy)
            {
                pillar_pt = Some((x, fy, z));
            }
        }
    }
    let (lx, ly, lz) = ledge_pt.expect("ledge point");
    let mut lslab = Slab::new(cpos(lx, ly, lz), p.stone);
    let mut lmask = CaveMask::empty();
    set_flag(
        &mut lslab,
        &mut lmask,
        (lx, ly, lz),
        p.decor.limestone,
        CaveMask::FLAG_PROTECT,
    );
    pass.apply_pass(&ctx, zone, &bl, &mut lmask, &mut lslab);
    assert_eq!(lslab.get(lx, ly, lz), Some(p.decor.limestone));

    let (px, py, pz) = pillar_pt.expect("pillar point");
    let mut pslab = Slab::new(cpos(px, py, pz), p.stone);
    let (pox, poy, poz) = pslab.origin();
    let mut pmask = CaveMask::empty();
    pslab.set(px, py, pz, p.air);
    pmask.set_kind(
        (px - pox) as usize,
        (py - poy) as usize,
        (pz - poz) as usize,
        CaveKind::A1Sinkhole,
    );
    pass.apply_pass(&ctx, zone, &bl, &mut pmask, &mut pslab);
    assert_eq!(pslab.get(px, py, pz), Some(p.air));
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
