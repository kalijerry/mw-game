//! `mw-far-terrain` 纯 CPU 公开接口接线与边界集成测试。
//!
//! 覆盖桥跨取样边界、前沿/小村/中景地标的惰性初始化与编号段隔离、
//! 剪影外壳去重与高 64 位坐标保持，以及远景取样器与整平索引的确定性。

use glam::DVec3;
use mw_far_terrain::{
    hamlet_cells, sample_bridge_columns, silhouette_to_cells, site_label, FarTerrain,
    FrontierLandmarks, HamletClearings, HamletLandmarks, LandmarkUpdate, ReliefLandmarks,
};
use mw_hamlet::{sites_in, BLOCKS, CELL, RADIUS};
use mw_sites::{CoarseBox, FRONTIER_PRESET};
use mw_stream::SlotMap;
use mw_world::{BlockDef, BlockPos, BlockRegistry, Coord, Registry, AIR};
use mw_worldgen::{
    envelope::ColumnEnvelope,
    landforms::bridge3d::bridge_in_cell,
    portals::NoPortals,
    province::LayeredProvinces,
    surface_ctx::{NoExclusion, SurfaceCtx},
    terrain::LayeredTerrain,
    Palette, WorldGen, FLAT_SURFACE,
};
use std::collections::BTreeSet;
use std::sync::Arc;

const FRONTIER_RANGE_START: u32 = (3 << 30) + (1 << 28);
const HAMLET_RANGE_START: u32 = (3 << 30) + (2 << 28);
const RELIEF_ID: u32 = (3 << 30) + (3 << 28);

fn full_registry() -> Arc<Registry> {
    let mut reg = Registry::new();
    Palette::register(&mut reg).unwrap();
    for name in BLOCKS
        .into_iter()
        .skip(1)
        .chain(mw_sites::EXTRA_BLOCKS.iter().copied())
        .chain(mw_sites::TOWER_EXTRA_BLOCKS.iter().copied())
        .chain(mw_sites::WONDER_EXTRA_BLOCKS.iter().copied())
    {
        if reg.lookup(name).is_none() {
            reg.register(BlockDef::solid(name, 1)).unwrap();
        }
    }
    Arc::new(reg)
}

fn identity_slots() -> SlotMap {
    Arc::new(|tex| tex as u16)
}

#[test]
fn bridge_sampling_respects_empty_and_degenerate_bounds() {
    let empty_update = LandmarkUpdate::default();
    assert!(empty_update.gone.is_empty() && empty_update.draws.is_empty());

    let palette = Palette::register(&mut Registry::new()).unwrap();
    let stone = palette.stone;
    let world = WorldGen::standard_v2(42, palette);
    let ctx = SurfaceCtx {
        gen: &world.ctx(),
        provinces: &LayeredProvinces::default(),
        portals: &NoPortals,
        exclusions: &NoExclusion,
    };
    let make_env = |y: Coord, span| ColumnEnvelope {
        base_top: (y, stone),
        bridge_span: span,
        carve_hint: None,
        water_tone_override: None,
    };
    let mut calls = 0usize;
    let mut env_none = |_: Coord, _: Coord| {
        calls += 1;
        make_env(64, None)
    };
    assert!(sample_bridge_columns(&ctx, [10, 0], [9, 0], &mut env_none).is_empty());
    assert!(sample_bridge_columns(&ctx, [0, 10], [0, 9], &mut env_none).is_empty());
    assert_eq!(calls, 0);

    let bridge = (-13..=13)
        .flat_map(|z| (-13..=13).map(move |x| (x, z)))
        .find_map(|(x, z)| bridge_in_cell(&ctx, x, z))
        .expect("标准种子应能找到石桥单元");
    let ((bx, _, bz), _) = mw_worldgen::landforms::bridge3d::sample_axis(&bridge, 16);
    let (min, max): ([Coord; 2], [Coord; 2]) = ([bx - 40, bz - 40], [bx + 40, bz + 40]);

    // bottom > top 应被过滤掉，不产生退化列。
    assert!(
        sample_bridge_columns(&ctx, min, max, |_, _| make_env(60, Some((90, 89, stone))))
            .is_empty()
    );

    // 有效跨段应被严格限制在 [min, max]、去重且可复现。
    let sample_once =
        || sample_bridge_columns(&ctx, min, max, |_, _| make_env(60, Some((80, 85, stone))));
    let first = sample_once();
    let second = sample_once();
    assert!(!first.is_empty());
    assert_eq!(first, second);
    let mut seen = BTreeSet::new();
    for (pos, top, mat) in &first {
        assert!((min[0]..=max[0]).contains(&pos.x));
        assert!((min[1]..=max[1]).contains(&pos.z));
        assert_eq!(pos.y, 80);
        assert_eq!(*top, 85);
        assert_eq!(*mat, stone);
        assert!(seen.insert((pos.x, pos.z)));
    }
}

#[test]
fn site_label_covers_all_tiers_and_fallbacks() {
    let wonders = [
        "frontier_wonder_cavern_citadel",
        "frontier_wonder_windcarved_arch",
        "frontier_wonder_resonance_ring",
        "frontier_wonder_rift_obelisk",
    ];
    for (i, label) in wonders.into_iter().enumerate() {
        assert_eq!(site_label(0, i as u16), label);
    }
    assert_eq!(site_label(0, 99), "frontier_wonder");
    assert_eq!(site_label(2, 0), "frontier_tower_cantilever_beacon");
    assert_eq!(site_label(2, 1), "frontier_tower_spiral_observatory");
    assert_eq!(site_label(2, 2), "frontier_tower_canyon_viaduct");
    assert_eq!(site_label(2, 3), "frontier_tower_geothermal_spire");
    assert_eq!(site_label(2, 4), "frontier_tower_chain_skywatch");
    assert_eq!(site_label(2, 99), "frontier_site");
    assert_eq!(site_label(1, 0), "frontier_site");
    assert_eq!(site_label(9, 9), "frontier_site");
}

#[test]
fn silhouette_to_cells_extracts_shell_dedups_and_keeps_high_coords() {
    let reg = full_registry();
    assert!(silhouette_to_cells(&[], &reg).is_empty());

    let empty_reg = Registry::new();
    let bx = |min, max, shade| CoarseBox { min, max, shade };
    let unit = bx([0, 60, 0], [2, 62, 2], 0);
    assert!(silhouette_to_cells(&[unit], &empty_reg).is_empty());

    // 3x3x3 立方体只保留外壳 26 格，不含中心 (1, 61, 1)。
    let shell = silhouette_to_cells(&[unit], &reg);
    assert_eq!(shell.len(), 26);
    assert!(!shell.iter().any(|(p, _)| *p == BlockPos::new(1, 61, 1)));

    // 高 64 位坐标不截断、不溢出，且重叠盒子按顺序覆盖材质并去重。
    let (base_x, base_y, base_z): (Coord, Coord, Coord) = (1 << 40, 120, -(1 << 39));
    let a = bx([base_x, base_y, base_z], [base_x + 1, base_y, base_z], 0);
    let b = bx(
        [base_x + 1, base_y, base_z],
        [base_x + 2, base_y, base_z],
        255,
    );
    let merged = silhouette_to_cells(&[a, b], &reg);
    assert_eq!(merged.len(), 3);
    assert!(merged.iter().all(|(p, id)| {
        p.x >= base_x && p.x <= base_x + 2 && p.y == base_y && p.z == base_z && *id != AIR
    }));
}

#[test]
fn frontier_and_hamlet_paint_lifecycle_and_id_ranges() {
    let (reg, slots, eye) = (full_registry(), identity_slots(), {
        let r = 3 * CELL;
        let site = sites_in(2026, &LayeredTerrain::default(), [-r, -r], [r, r])[0];
        DVec3::new(site.x as f64, site.y as f64, site.z as f64)
    });
    let mut frontier = FrontierLandmarks::default();
    let ignored = frontier.paint(
        "default",
        2026,
        eye,
        512.0,
        Some(&reg),
        Some(&slots),
        |_| false,
    );
    assert!(ignored.gone.is_empty() && ignored.draws.is_empty());
    assert_eq!(frontier.reach(eye, 512.0), 0.0);

    let miss = frontier.paint(FRONTIER_PRESET, 2026, eye, 512.0, None, None, |_| false);
    assert!(miss.gone.is_empty() && miss.draws.is_empty());

    let _ = frontier.paint(
        FRONTIER_PRESET,
        2026,
        eye,
        768.0,
        Some(&reg),
        Some(&slots),
        |_| false,
    );
    let f_gone = frontier.withdraw();
    let f_ids: BTreeSet<u32> = f_gone.iter().map(|id| id.0).collect();
    assert_eq!(frontier.reach(eye, 768.0), 0.0);
    assert_eq!(frontier.withdraw(), f_gone);
    assert!(f_ids
        .iter()
        .all(|&id| (FRONTIER_RANGE_START..HAMLET_RANGE_START).contains(&id)));

    let mut hamlet = HamletLandmarks::default();
    let no_seed = hamlet.paint(None, eye, 512.0, Some(&reg), Some(&slots), |_| false);
    let no_ctx = hamlet.paint(Some(2026), eye, 512.0, None, None, |_| false);
    assert!(no_seed.gone.is_empty() && no_seed.draws.is_empty());
    assert!(no_ctx.gone.is_empty() && no_ctx.draws.is_empty());

    let _ = hamlet.paint(Some(2026), eye, 512.0, Some(&reg), Some(&slots), |_| false);
    let h_gone = hamlet.withdraw();
    let h_ids: BTreeSet<u32> = h_gone.iter().map(|id| id.0).collect();
    assert!(!h_ids.is_empty(), "已知小村坐标附近应登记至少一个远景地标");
    assert!(h_ids
        .iter()
        .all(|&id| (HAMLET_RANGE_START..RELIEF_ID).contains(&id)));
    assert!(f_ids.is_disjoint(&h_ids));
    assert_eq!(hamlet.reach(eye, 512.0), 0.0);
    assert_eq!(hamlet.withdraw(), h_gone);
    let off = hamlet.paint(None, eye, 512., Some(&reg), Some(&slots), |_| false);
    assert_eq!(off.gone, h_gone);
    assert!(hamlet.withdraw().is_empty());
}

#[test]
fn relief_lazy_guards_and_hamlet_cells_bounds() {
    let (reg, slots) = (full_registry(), identity_slots());
    let mut relief = ReliefLandmarks::default();
    assert_eq!(relief.reach(DVec3::ZERO, 256.0), 0.0);
    assert!(relief.withdraw().is_empty());

    // 无种子、非正视距、缺少资源及切换种子均不启动后台任务。
    for (seed, sight, use_res) in [
        (None, 256.0, true),
        (Some(42), 0.0, true),
        (Some(42), 256.0, false),
        (Some(7), 0.0, true),
    ] {
        let u = relief.paint(
            seed.map(|s| (s, 2)),
            DVec3::ZERO,
            sight,
            use_res.then_some(&reg),
            use_res.then_some(&slots),
            |_| false,
        );
        assert!(u.gone.is_empty() && u.draws.is_empty());
    }
    assert!(relief.withdraw().is_empty());

    let r = 3 * CELL;
    let site = sites_in(2026, &LayeredTerrain::default(), [-r, -r], [r, r])[0];
    assert!(hamlet_cells(&site, &Registry::new()).is_empty());
    let cells = hamlet_cells(&site, &reg);
    assert!(!cells.is_empty());
    assert!(cells.iter().all(|(p, id)| (p.x - site.x).abs() <= RADIUS
        && (p.z - site.z).abs() <= RADIUS
        && *id != AIR));
}

#[test]
fn sampler_and_clearings_boundaries_at_high_coords() {
    let empty = HamletClearings::empty();
    let (far_x, far_z): (Coord, Coord) = (1_000_000_000_000, -1_000_000_000_000);
    assert_eq!(empty.ground_at(far_x, far_z), None);
    assert!(
        !empty.touches(far_x, far_z, 16) && !empty.touches(0, 0, 0) && !empty.touches(0, 0, -4)
    );

    let flat = FarTerrain::new(123, true, 2).unwrap();
    let env = flat.column_envelope(far_x, far_z);
    assert_eq!(
        (env.base_top.0, env.bridge_span, env.carve_hint),
        (FLAT_SURFACE, None, None)
    );
    assert_eq!(env.water_tone_override, None);
    assert!(flat.far_tree(far_x, far_z, 4).is_none());

    let world = FarTerrain::new(123, false, 2).unwrap();
    assert_eq!(world.bed(far_x, far_z), world.bed(far_x, far_z));
    assert_eq!(
        world.under_water(far_x, far_z),
        world.under_water(far_x, far_z)
    );
    assert_eq!(
        world.far_tree(far_x, far_z, 4),
        world.far_tree(far_x, far_z, 4)
    );
    assert_ne!(
        world.column(far_x, far_z),
        world.column(far_x + (1 << 32), far_z)
    );
}
