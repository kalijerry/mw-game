//! 地下洞穴 `5a`（A6 与 `lava_v2`）跨区块邻水判定、掩码优先级与槽壁保护位回归测试。

use mw_world::{ChunkPos, Coord, Registry};
use mw_worldgen::access::{ChunkAccess, Slab, SIZE};
use mw_worldgen::cave_basalt::{tube_for_node, BasaltLavaPass, BasaltTube, SALT_A6_LEDGE};
use mw_worldgen::cave_graph::{region_nodes, CaveNode};
use mw_worldgen::cave_mask::{CaveKind, CaveMask};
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

fn find_basalt_tube(cfg: LavaV2Config) -> (i64, BasaltTube) {
    let pred = |s: i64, g: &WorldGen, n: &CaveNode| {
        let t = tube_for_node(s, n, cfg)?;
        let (cx, fy, cz) = t.center;
        (t.dims.1 >= 8
            && g.ctx().height.surface(s, cx, cz) >= fy + t.dims.2 + 6
            && ZoneParams::sample(s, cx, cz).heat >= cfg.heat_threshold)
            .then_some(t)
    };
    for seed in [42, 2026, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10] {
        let g = make_gen(seed);
        for rz in -10..=10 {
            for rx in -10..=10 {
                for n in region_nodes(seed, rx, rz) {
                    if let Some(t) = pred(seed, &g, &n) {
                        return (seed, t);
                    }
                }
            }
        }
    }
    panic!("basalt tube not found");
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
    let (seed, t) = find_basalt_tube(cfg);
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
fn basalt_trough_wall_respects_protection_and_flooded_aquifer() {
    let cfg = LavaV2Config::default();
    let (seed, t) = find_basalt_tube(cfg);
    let gen = make_gen(seed);
    let (ctx, p) = (gen.ctx(), gen.ctx().palette);
    let ((cx0, fy, cz0), (len, hw, _, _)) = (t.center, t.dims);
    let (pass, bl, zone) = (
        BasaltLavaPass::new(),
        CaveBlocksV2::default(),
        ZoneParams::sample(seed, cx0, cz0),
    );
    let (wy, pad) = (fy - 1, len / 2 + hw + 2);
    let mut wall_pt = None;
    'scan: for dz in -pad..=pad {
        for dx in -pad..=pad {
            let (x, z) = (cx0 + dx, cz0 + dz);
            let (s, perp) = t.project(x, z);
            if s.abs() > len / 2 || perp.abs() > hw {
                continue;
            }
            let mut bslab = Slab::new(cpos(x, wy, z), p.stone);
            let (ox, oy, oz) = bslab.origin();
            let mut bmask = CaveMask::empty();
            pass.apply_pass(&ctx, zone, &bl, &mut bmask, &mut bslab);
            let lined = bmask.flags((x - ox) as usize, (wy - oy) as usize, (z - oz) as usize)
                & CaveMask::FLAG_LINED
                != 0;
            if bslab.get(x, wy, z) == Some(p.lava.basalt) && lined {
                wall_pt = Some((x, wy, z));
                break 'scan;
            }
        }
    }
    let wpt = wall_pt.expect("trough wall cell (ap == tw + 1 at y == fy - 1)");

    let (mut pslab, mut pmask) = (
        Slab::new(cpos(wpt.0, wpt.1, wpt.2), p.stone),
        CaveMask::empty(),
    );
    set_flag(
        &mut pslab,
        &mut pmask,
        wpt,
        p.decor.limestone,
        CaveMask::FLAG_PROTECT,
    );
    pass.apply_pass(&ctx, zone, &bl, &mut pmask, &mut pslab);
    assert_eq!(pslab.get(wpt.0, wpt.1, wpt.2), Some(p.decor.limestone));

    let (mut aslab, mut amask) = (
        Slab::new(cpos(wpt.0, wpt.1, wpt.2), p.stone),
        CaveMask::empty(),
    );
    let (ax, ay, az) = aslab.origin();
    set_flag(&mut aslab, &mut amask, wpt, p.water, CaveMask::FLAG_FLOODED);
    amask.set_kind(
        (wpt.0 - ax) as usize,
        (wpt.1 - ay) as usize,
        (wpt.2 - az) as usize,
        CaveKind::A7Aquifer,
    );
    pass.apply_pass(&ctx, zone, &bl, &mut amask, &mut aslab);
    assert_eq!(aslab.get(wpt.0, wpt.1, wpt.2), Some(p.water));
}
