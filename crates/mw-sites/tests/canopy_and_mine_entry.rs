//! 露天清树包络（`canopy.rs`）、矿井地表入口升级与跨区块顺序无关回归测试。

use mw_sites::{
    build_dungeon_output, clear_canopy_for_site, dress_frontier, sites_in_padded_rect,
    BlockPalette, CanopyShape, DungeonArchetype, ExclusionSet, HutArchetype, PlanCtx, PlannedSite,
    SiteStage, Tier, WonderArchetype, DUNGEON_EXTRA_BLOCKS, EXTRA_BLOCKS,
};
use mw_world::{coord, BlockDef, BlockId, BlockRegistry, Chunk, ChunkPos, LocalPos, Registry};
use mw_worldgen::climate::LatticeClimate;
use mw_worldgen::terrain::{HeightSource, LayeredTerrain};
use mw_worldgen::{digest, GenCtx, Palette, SerialDispatch, Slab, Stage, WorldGen};
use std::collections::BTreeMap;

fn setup_frontier(seed: i64) -> (BlockPalette, WorldGen, WorldGen) {
    let mut reg = Registry::new();
    let pal = Palette::register(&mut reg).unwrap();
    for &name in EXTRA_BLOCKS.iter().chain(DUNGEON_EXTRA_BLOCKS.iter()) {
        if reg.lookup(name).is_none() {
            reg.register(BlockDef::solid(name, 1)).unwrap();
        }
    }
    let bp = BlockPalette::from_lookup(&pal, |n| reg.lookup(n));
    let std_gen = WorldGen::standard(seed, pal.clone());
    let fr_gen = dress_frontier(
        WorldGen::standard(seed, pal),
        mw_sites::FRONTIER_PRESET,
        |n| reg.lookup(n),
    );
    (bp, std_gen, fr_gen)
}

fn find_near(seed: i64, xz: [i64; 2], tier: Tier, arch: u16) -> PlannedSite {
    let (h, c, ex) = (
        LayeredTerrain::default(),
        LatticeClimate::default(),
        ExclusionSet::empty(),
    );
    let ctx = PlanCtx {
        seed,
        height: &h,
        climate: &c,
        exclusions: &ex,
    };
    let near = sites_in_padded_rect(&ctx, xz[0] - 2048, xz[1] - 2048, xz[0] + 2048, xz[1] + 2048);
    let site = near
        .into_iter()
        .filter(|s| s.tier == tier && s.archetype == arch)
        .min_by_key(|s| (s.anchor[0] - xz[0]).abs() + (s.anchor[2] - xz[1]).abs())
        .unwrap_or_else(|| panic!("未找到 {tier:?} arch={arch} 附近站点 {xz:?}"));
    eprintln!(
        "found {tier:?} arch={arch} near {xz:?} -> {:?}",
        site.anchor
    );
    site
}

fn canopy_chunks(site: &PlannedSite) -> Vec<ChunkPos> {
    let clear = clear_canopy_for_site(site).expect("站点应返回清树包络");
    let (x0, x1, z0, z1) = clear.shape.bbox_xz();
    let mut out = Vec::new();
    for cy in clear.min_y.div_euclid(16)..=clear.max_y.div_euclid(16) {
        for cz in z0.div_euclid(16)..=z1.div_euclid(16) {
            for cx in x0.div_euclid(16)..=x1.div_euclid(16) {
                let p = (coord(cx as i32), coord(cy as i32), coord(cz as i32));
                out.push(ChunkPos::new(p.0, p.1, p.2));
            }
        }
    }
    out
}

fn block_at(map: &BTreeMap<ChunkPos, Chunk>, x: i64, y: i64, z: i64) -> Option<BlockId> {
    let p = (
        coord(x.div_euclid(16) as i32),
        coord(y.div_euclid(16) as i32),
        coord(z.div_euclid(16) as i32),
    );
    let lp = LocalPos::new(
        x.rem_euclid(16) as u8,
        y.rem_euclid(16) as u8,
        z.rem_euclid(16) as u8,
    );
    map.get(&ChunkPos::new(p.0, p.1, p.2)).map(|c| c.get(lp))
}

#[test]
fn canopy_rules_and_bounds_clamping() {
    let (h, c, ex) = (
        LayeredTerrain::default(),
        LatticeClimate::default(),
        ExclusionSet::empty(),
    );
    let ctx = PlanCtx {
        seed: 2026,
        height: &h,
        climate: &c,
        exclusions: &ex,
    };
    let mut seen = [false; 7];
    for s in sites_in_padded_rect(&ctx, -4096, -4096, 4096, 4096) {
        let [lo, hi] = s.bounds;
        let clear = clear_canopy_for_site(&s);
        if let Some(cl) = clear {
            let (x0, x1, z0, z1) = cl.shape.bbox_xz();
            assert!(x0 >= lo[0] && x1 <= hi[0] && z0 >= lo[2] && z1 <= hi[2]);
            assert!(cl.min_y >= 1 && cl.max_y <= 254 && cl.min_y <= cl.max_y);
        }
        match s.tier {
            Tier::Outpost => {
                let is_canopy =
                    HutArchetype::from_u16(s.archetype) == Some(HutArchetype::CanopyWatch);
                seen[usize::from(!is_canopy)] = true;
                assert_eq!(clear.is_none(), is_canopy);
            }
            Tier::Wonder => match WonderArchetype::from_u16(s.archetype).unwrap() {
                WonderArchetype::CavernCitadel => {
                    seen[2] = true;
                    assert!(clear.is_none());
                }
                WonderArchetype::ResonanceRing => {
                    seen[3] = true;
                    assert!(matches!(clear.unwrap().shape, CanopyShape::Disc { .. }));
                }
                WonderArchetype::RiftObelisk => {
                    seen[4] = true;
                    assert!(matches!(clear.unwrap().shape, CanopyShape::Disc { .. }));
                }
                WonderArchetype::WindcarvedArch => {
                    assert!(matches!(clear.unwrap().shape, CanopyShape::Rect { .. }));
                }
            },
            Tier::Dungeon => {
                let is_mine =
                    DungeonArchetype::from_u16(s.archetype) == Some(DungeonArchetype::ShaftMine);
                seen[if is_mine { 5 } else { 6 }] = true;
                assert_eq!(clear.is_some(), is_mine);
            }
            Tier::Village | Tier::Tower => assert!(clear.is_some()),
        }
    }
    assert!(seen.iter().all(|&v| v), "样本未覆盖全部原型分支: {seen:?}");
}

#[test]
fn real_sites_clear_trees_including_overhangs_and_preserve_ground_and_beams() {
    let (bp, std_gen, fr_gen) = setup_frontier(2026);
    let pal = &fr_gen.palette;
    let targets = [
        ([-721, -257], Tier::Village, 1u16, "village_river_boardwalk"),
        ([-977, 675], Tier::Wonder, 2u16, "wonder_resonance_ring"),
        ([-188, -266], Tier::Tower, 0u16, "tower_cantilever_beacon"),
        ([338, 81], Tier::Dungeon, 0u16, "dungeon_shaft_mine"),
    ];
    for (xz, tier, arch, label) in targets {
        let site = find_near(2026, xz, tier, arch);
        let clear = clear_canopy_for_site(&site).unwrap();
        let coords = canopy_chunks(&site);
        let before: BTreeMap<_, _> = coords
            .iter()
            .copied()
            .zip(std_gen.chunks_with(&coords, &SerialDispatch))
            .collect();
        let after: BTreeMap<_, _> = coords
            .iter()
            .copied()
            .zip(fr_gen.chunks_with(&coords, &SerialDispatch))
            .collect();
        let (x0, x1, z0, z1) = clear.shape.bbox_xz();
        let (mut stray_upper, mut kept_ground) = (0usize, 0usize);
        for z in z0..=z1 {
            for x in x0..=x1 {
                if !clear.shape.contains_xz(x, z) {
                    continue;
                }
                for y in (site.bounds[1][1] + 1)..=clear.max_y {
                    if block_at(&after, x, y, z).is_some_and(|b| pal.is_tree(b)) {
                        stray_upper += 1;
                    }
                }
                let gy = site.anchor[1] - 3;
                if let (Some(b0), Some(b1)) =
                    (block_at(&before, x, gy, z), block_at(&after, x, gy, z))
                {
                    if !pal.is_tree(b0) && b0 != pal.air && b0 == b1 {
                        kept_ground += 1;
                    }
                }
            }
        }
        assert_eq!(
            stray_upper, 0,
            "{label} 上层悬挑区块残留树木: {stray_upper}"
        );
        assert!(kept_ground > 0, "{label} 未能验证自然地形完整保留");
        if label == "dungeon_shaft_mine" {
            let [ax, _, az] = site.anchor;
            let surf = LayeredTerrain::default().surface(2026, ax, az);
            for dy in 1..=3 {
                for (dx, dz) in [(-2i64, -2i64), (2, -2), (-2, 2), (2, 2)] {
                    let b = block_at(&after, ax + dx, surf + dy, az + dz);
                    assert_eq!(b, Some(bp.dungeons.log));
                }
            }
        }
    }
}

#[test]
fn shaft_mine_minehead_roof_rails_and_order_independence() {
    let (bp, _std_gen, wg) = setup_frontier(2026);
    let (h, c, ex) = (
        LayeredTerrain::default(),
        LatticeClimate::default(),
        ExclusionSet::empty(),
    );
    let mine = find_near(2026, [338, 81], Tier::Dungeon, 0);
    let out = build_dungeon_output(2026, &mine, DungeonArchetype::ShaftMine, &h, &bp);
    let (m, [ax, _, az]) = (&bp.dungeons, mine.anchor);
    let surf = h.surface(2026, ax, az);
    let at = |p: [i64; 3]| out.ops.iter().find(|o| o.world == p).map(|o| o.block);
    for dz in -2..=2i64 {
        assert_eq!(at([ax, surf + 5, az + dz]), Some(m.planks));
        assert_eq!(at([ax - 3, surf + 4, az + dz]), Some(bp.huts.plank_slab));
        assert_eq!(at([ax + 3, surf + 4, az + dz]), Some(bp.huts.plank_slab));
    }
    for dy in 1..=4i64 {
        assert_eq!(at([ax, surf + dy, az]), Some(m.air));
    }
    for dz in 2..=6i64 {
        let g = h.surface(2026, ax, az + dz);
        let blk = at([ax, g + 1, az + dz]);
        assert!(blk == Some(m.rail) || blk == Some(m.rail_booster));
    }
    assert_eq!(
        at([ax, h.surface(2026, ax, az + 7) + 1, az + 7]),
        Some(m.log)
    );
    for y in (surf - 16)..=surf {
        assert_eq!(at([ax, y, az - 1]), Some(m.ladder));
    }
    let ring = find_near(2026, [-977, 675], Tier::Wonder, 2);
    let gctx = GenCtx {
        seed: 2026,
        palette: &wg.palette,
        height: &h,
        climate: &c,
        deposits: &*wg.deposits,
    };
    for site in [&ring, &mine] {
        let coords = canopy_chunks(site);
        let run = |order: &[ChunkPos]| -> Vec<(ChunkPos, u64)> {
            let st = SiteStage::new(bp.clone(), ex.clone());
            let mut res: Vec<_> = order
                .iter()
                .map(|&p| {
                    let mut s = Slab::new(p, wg.palette.leaves);
                    st.apply(&gctx, &mut s);
                    (p, digest(&s.chunk))
                })
                .collect();
            res.sort_by_key(|(p, _)| (p.x, p.y, p.z));
            res
        };
        let (fwd, mut rev, mut mix) = (run(&coords), coords.clone(), coords.clone());
        rev.reverse();
        mix.sort_by_key(|p| ((p.x * 37) ^ (p.y * 13) ^ (p.z * 91)).rem_euclid(127));
        assert_eq!(fwd, run(&rev));
        assert_eq!(fwd, run(&mix));
    }
}
