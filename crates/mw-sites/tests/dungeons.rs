//! Tier 2 立体地牢与经典遗迹变体拓扑、距离环、物理安全与顺序无关测试。

use mw_sites::{
    build_dungeon_output, sites_in_padded_rect, BlockPalette, DungeonArchetype, ExclusionSet,
    PlanCtx, SiteStage, Tier, DUNGEON_EXTRA_BLOCKS, DUNGEON_HAZARD_MIN_RADIUS,
    DUNGEON_VILLAGE_MIN_DIST, EXTRA_BLOCKS, OPTIONAL_BLOCKS,
};
use mw_world::{coord, BlockDef, BlockRegistry, ChunkPos, Registry};
use mw_worldgen::climate::LatticeClimate;
use mw_worldgen::terrain::{HeightSource, LayeredTerrain};
use mw_worldgen::{digest, GenCtx, Palette, Slab, Stage, WorldGen};
use std::collections::BTreeSet;

fn base_palette(with_optional: bool) -> (Registry, BlockPalette, WorldGen) {
    let mut reg = Registry::new();
    let palette = Palette::register(&mut reg).unwrap();
    for &name in EXTRA_BLOCKS.iter().chain(DUNGEON_EXTRA_BLOCKS.iter()) {
        if reg.lookup(name).is_none() {
            reg.register(BlockDef::solid(name, 1)).unwrap();
        }
    }
    if with_optional {
        for &name in OPTIONAL_BLOCKS {
            if reg.lookup(name).is_none() {
                reg.register(BlockDef::solid(name, 1)).unwrap();
            }
        }
    }
    let mut bp = BlockPalette::from_lookup(&palette, |n| reg.lookup(n));
    if with_optional {
        if let Some(sig) = mw_sites::SignalPalette::from_lookup(|n| reg.lookup(n)) {
            bp = bp.with_signals(sig);
        }
        if let Some(late) = mw_sites::LateCavePalette::from_lookup(|n| reg.lookup(n)) {
            bp = bp.with_late_cave(late);
        }
    }
    let wg = WorldGen::standard(2026, palette);
    (reg, bp, wg)
}

#[test]
fn all_archetypes_spawn_and_respect_ring_and_village_distance() {
    let height = LayeredTerrain::default();
    let climate = LatticeClimate::default();
    let ex = ExclusionSet::empty();
    let r_min_sq = i128::from(DUNGEON_HAZARD_MIN_RADIUS) * i128::from(DUNGEON_HAZARD_MIN_RADIUS);
    let v_min_sq = i128::from(DUNGEON_VILLAGE_MIN_DIST) * i128::from(DUNGEON_VILLAGE_MIN_DIST);

    let mut seen_global = BTreeSet::new();
    for seed in [0i64, -17, 2026] {
        let ctx = PlanCtx {
            seed,
            height: &height,
            climate: &climate,
            exclusions: &ex,
        };
        let sites = sites_in_padded_rect(&ctx, -4096, -4096, 4096, 4096);
        let villages: Vec<_> = sites.iter().filter(|s| s.tier == Tier::Village).collect();
        let dungeons: Vec<_> = sites.iter().filter(|s| s.tier == Tier::Dungeon).collect();
        assert!(!dungeons.is_empty(), "seed={seed} 应生成 Tier 2 地牢");

        let mut seen = BTreeSet::new();
        for d in &dungeons {
            let arch = DungeonArchetype::from_u16(d.archetype).expect("合法地牢原型");
            seen.insert(arch);
            seen_global.insert(arch);
            let dist_origin_sq = i128::from(d.anchor[0]).pow(2) + i128::from(d.anchor[2]).pow(2);
            if matches!(
                arch,
                DungeonArchetype::VolcanicPump | DungeonArchetype::GlacialFissure
            ) {
                assert!(
                    dist_origin_sq >= r_min_sq,
                    "seed={seed} {arch:?} 出现在近域 r < 240: {:?}",
                    d.anchor
                );
            }
            // 地牢地表入口对齐 anchor[0], anchor[2]，验证距所有村庄 >= 80 且不重叠。
            for v in &villages {
                let d2 = i128::from(d.anchor[0] - v.anchor[0]).pow(2)
                    + i128::from(d.anchor[2] - v.anchor[2]).pow(2);
                assert!(
                    d2 >= v_min_sq,
                    "seed={seed} {arch:?} 入口距村庄不足 80: d2={d2}"
                );
                let overlap = d.padded_xz[0] <= v.padded_xz[2]
                    && d.padded_xz[2] >= v.padded_xz[0]
                    && d.padded_xz[1] <= v.padded_xz[3]
                    && d.padded_xz[3] >= v.padded_xz[1];
                assert!(!overlap, "seed={seed} {arch:?} 与村庄包围盒重叠");
            }
            // 合法生态校验。
            assert!(arch.is_valid_for([d.anchor[0], d.anchor[2]], &d.metrics));
            // 水平包围盒不得突破 Tier::Dungeon R_max = 48。
            let [bmin, bmax] = d.bounds;
            assert!((d.anchor[0] - bmin[0]).abs() <= 48 && (bmax[0] - d.anchor[0]).abs() <= 48);
            assert!((d.anchor[2] - bmin[2]).abs() <= 48 && (bmax[2] - d.anchor[2]).abs() <= 48);
        }
        assert!(seen.len() >= 5, "seed={seed} 应覆盖大部分原型: {seen:?}");
    }
    assert_eq!(
        seen_global.len(),
        DungeonArchetype::ALL.len(),
        "多组种子应覆盖全部 6+1 原型，实际: {seen_global:?}"
    );
}

#[test]
fn entrance_connectivity_dryness_fallbacks_and_gravity_traps() {
    let (_reg, bp, _wg) = base_palette(false);
    assert!(bp.signals.is_none());
    assert!(bp.late_cave.is_none());
    let height = LayeredTerrain::default();
    let climate = LatticeClimate::default();
    let ex = ExclusionSet::empty();
    let ctx = PlanCtx {
        seed: 2026,
        height: &height,
        climate: &climate,
        exclusions: &ex,
    };
    let sites = sites_in_padded_rect(&ctx, -4096, -4096, 4096, 4096);
    let m = &bp.dungeons;

    for arch in DungeonArchetype::ALL {
        let site = sites
            .iter()
            .find(|s| {
                s.tier == Tier::Dungeon && DungeonArchetype::from_u16(s.archetype) == Some(arch)
            })
            .unwrap_or_else(|| panic!("未找到 {arch:?} 样本"));
        let out = build_dungeon_output(2026, site, arch, &height, &bp);
        assert!(!out.ops.is_empty(), "{arch:?} 不应为空");

        let [ax, _, az] = site.anchor;
        let surf = height.surface(2026, ax, az);
        // 地表入口上方净空，不被埋。
        let top_air = out
            .ops
            .iter()
            .any(|op| op.world == [ax, surf + 1, az] && op.block == bp.air);
        assert!(top_air, "{arch:?} 地表入口上方应保持空气净空");

        // 非 flooded 原型严禁出现水或熔岩。
        if !arch.allows_water() {
            let bad = out
                .ops
                .iter()
                .find(|op| op.block == m.water || op.block == m.lava);
            assert!(bad.is_none(), "{arch:?} 非淹没区不应含流体: {bad:?}");
        }

        // UNBREAKABLE 固定件不得置于入口中心轴 (ax, y, az)。
        let blocked = out.ops.iter().find(|op| {
            bp.env.is_unbreakable(op.block)
                && op.world[0] == ax
                && op.world[2] == az
                && op.world[1] >= surf - 6
        });
        assert!(
            blocked.is_none(),
            "{arch:?} 不可开采块阻塞入口轴: {blocked:?}"
        );

        // 专项检查。
        match arch {
            DungeonArchetype::BuriedCatacomb => {
                let sand_traps = out
                    .ops
                    .iter()
                    .filter(|op| op.block == m.sand || op.block == m.red_sand)
                    .count();
                assert!(sand_traps >= 4, "流沙陵墓应保留 TrapGravity 沙舌");
                assert!(arch.has_trap_gravity());
            }
            DungeonArchetype::SunkenAqueduct => {
                let has_ladder = out.ops.iter().any(|op| op.block == m.ladder);
                let has_fallback = out.ops.iter().any(|op| {
                    op.block == m.hatch || op.block == m.door_lower || op.block == m.marker
                });
                assert!(
                    has_ladder && has_fallback,
                    "引水渠在无电路注入时仍应可通行并回退"
                );
            }
            DungeonArchetype::FungalSanctuary => {
                let has_base_flora = out.ops.iter().any(|op| {
                    op.block == m.glow_fern
                        || op.block == m.spore_bulb
                        || op.block == m.deep_glow_lichen
                });
                assert!(
                    has_base_flora,
                    "菌光圣殿在 late_terrain=None 时应使用底座发光植物"
                );
                assert!(out.ops.iter().all(|op| op.block.0 < _reg.len() as u32));
            }
            _ => {}
        }
    }
}

#[test]
fn dungeon_generation_is_order_independent_across_6x6_chunks() {
    let (_reg, bp, wg) = base_palette(false);
    let height = LayeredTerrain::default();
    let climate = LatticeClimate::default();
    let ex = ExclusionSet::empty();
    let ctx = PlanCtx {
        seed: 2026,
        height: &height,
        climate: &climate,
        exclusions: &ex,
    };
    let site = sites_in_padded_rect(&ctx, -2048, -2048, 2048, 2048)
        .into_iter()
        .find(|s| s.tier == Tier::Dungeon)
        .expect("应存在至少一座地牢");
    let cx0 = site.anchor[0].div_euclid(16) - 2;
    let cy0 = (site.anchor[1] - 16).div_euclid(16);
    let cz0 = site.anchor[2].div_euclid(16) - 2;
    let mut coords = Vec::with_capacity(36);
    for dz in 0..6i64 {
        for dx in 0..6i64 {
            coords.push(ChunkPos::new(
                coord((cx0 + dx) as i32),
                coord(cy0 as i32),
                coord((cz0 + dz) as i32),
            ));
        }
    }
    let gctx = GenCtx {
        seed: 2026,
        palette: &wg.palette,
        height: &height,
        climate: &climate,
        deposits: &*wg.deposits,
    };
    let run_order = |order: &[ChunkPos]| -> Vec<(ChunkPos, u64)> {
        let stage = SiteStage::new(bp.clone(), ex.clone());
        let mut out = Vec::with_capacity(order.len());
        for &p in order {
            let mut s = Slab::new(p, mw_world::AIR);
            stage.apply(&gctx, &mut s);
            out.push((p, digest(&s.chunk)));
        }
        out.sort_by_key(|(p, _)| (p.x, p.y, p.z));
        out
    };
    let fwd = run_order(&coords);
    let mut rev_coords = coords.clone();
    rev_coords.reverse();
    let rev = run_order(&rev_coords);
    let mut mix_coords = coords.clone();
    mix_coords.sort_by_key(|p| ((p.x as i64 * 37) ^ (p.z as i64 * 91)).rem_euclid(101));
    let mix = run_order(&mix_coords);
    assert_eq!(fwd, rev, "正序与逆序 digest 应完全一致");
    assert_eq!(fwd, mix, "正序与乱序 digest 应完全一致");
}
