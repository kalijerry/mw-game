//! `#2802` 门控入口雕刻与远景包络联动验收测试。

use mw_world::{ChunkPos, Registry};
use mw_worldgen::access::{digest, ChunkAccess, Slab, SIZE};
use mw_worldgen::envelope::ColumnEnvelope;
use mw_worldgen::generator::WorldGen;
use mw_worldgen::palette::Palette;
use mw_worldgen::portal_carve::{
    apply_portal_envelope, column_envelope_with_portals, portals_in_unexcluded, MaskedPortals,
    PortalCarveStage,
};
use mw_worldgen::portals::{DefaultPortals, PortalKind, PortalSource, PortalSpec};
use mw_worldgen::province::{calm_weight, LandformProvince};
use mw_worldgen::surface_ctx::{ExclusionMask, NoExclusion, StageV2, SurfaceCtx};
use mw_worldgen::terrain::SEA_LEVEL;
use mw_worldgen::GenCtx;

struct BoxExclusion {
    x0: i64,
    z0: i64,
    x1: i64,
    z1: i64,
}

impl ExclusionMask for BoxExclusion {
    fn excludes_surface(&self, x: i64, z: i64, radius: i64) -> bool {
        x + radius >= self.x0
            && x - radius <= self.x1
            && z + radius >= self.z0
            && z - radius <= self.z1
    }
}

struct FixedPortals(Vec<PortalSpec>);

impl PortalSource for FixedPortals {
    fn portals_in(&self, _ctx: &GenCtx, x0: i64, z0: i64, x1: i64, z1: i64) -> Vec<PortalSpec> {
        self.0
            .iter()
            .copied()
            .filter(|s| {
                let r = i64::from(s.radius);
                s.anchor.0 + r >= x0
                    && s.anchor.0 - r <= x1
                    && s.anchor.2 + r >= z0
                    && s.anchor.2 - r <= z1
            })
            .collect()
    }

    fn roof_unlock_y(&self, _ctx: &GenCtx, x: i64, z: i64) -> Option<i64> {
        self.0
            .iter()
            .filter(|s| {
                let (dx, dz, r) = (x - s.anchor.0, z - s.anchor.2, i64::from(s.radius));
                dx * dx + dz * dz <= r * r
            })
            .map(|s| s.throat_bottom)
            .min()
    }
}

fn setup(seed: i64) -> WorldGen {
    let mut reg = Registry::new();
    let pal = Palette::register(&mut reg).unwrap();
    WorldGen::standard(seed, pal)
}

#[test]
fn all_six_portal_kinds_exist_across_seeds() {
    for seed in [7, 42, -99] {
        let wg = setup(seed);
        let ctx = wg.ctx();
        let all = DefaultPortals.portals_in(&ctx, -2000, -2000, 2000, 2000);
        assert!(all.iter().all(|p| calm_weight(p.anchor.0, p.anchor.2) > 0));
        for kind in PortalKind::ALL {
            assert!(
                all.iter().any(|p| p.kind == kind),
                "seed={seed} missing {kind:?}"
            );
        }
    }
}

#[test]
fn exclusion_mask_blocks_portals_and_carving() {
    let wg = setup(7);
    let gen = wg.ctx();
    let sample = DefaultPortals.portals_in(&gen, -600, -600, 600, 600);
    let target = sample[0];
    let ex = BoxExclusion {
        x0: target.anchor.0 - 40,
        z0: target.anchor.2 - 40,
        x1: target.anchor.0 + 40,
        z1: target.anchor.2 + 40,
    };
    let masked = MaskedPortals::new(&DefaultPortals, &ex);
    assert!(masked
        .portals_in(
            &gen,
            target.anchor.0 - 8,
            target.anchor.2 - 8,
            target.anchor.0 + 8,
            target.anchor.2 + 8,
        )
        .is_empty());

    let sctx = SurfaceCtx {
        gen: &gen,
        provinces: &mw_worldgen::province::StandardProvinces,
        portals: &DefaultPortals,
        exclusions: &ex,
    };
    assert!(portals_in_unexcluded(
        &sctx,
        target.anchor.0 - 8,
        target.anchor.2 - 8,
        target.anchor.0 + 8,
        target.anchor.2 + 8,
    )
    .is_empty());

    let pos = ChunkPos::new(
        target.anchor.0.div_euclid(SIZE) as i32,
        target.anchor.1.div_euclid(SIZE) as i32,
        target.anchor.2.div_euclid(SIZE) as i32,
    );
    let base = wg.chunk(pos);
    let mut slab = Slab {
        pos,
        chunk: base.clone(),
    };
    PortalCarveStage.apply_v2(&sctx, &mut slab);
    assert_eq!(digest(&base), digest(&slab.chunk));
}

#[test]
fn non_portal_columns_keep_four_block_roof_and_calm_zone_is_noop() {
    let wg = setup(42);
    let gen = wg.ctx();
    let sctx = SurfaceCtx {
        gen: &gen,
        provinces: &mw_worldgen::province::StandardProvinces,
        portals: &DefaultPortals,
        exclusions: &NoExclusion,
    };
    let calm_pos = ChunkPos::new(0, 4, 0);
    let calm_base = wg.chunk(calm_pos);
    let mut calm_slab = Slab {
        pos: calm_pos,
        chunk: calm_base.clone(),
    };
    PortalCarveStage.apply_v2(&sctx, &mut calm_slab);
    assert_eq!(digest(&calm_base), digest(&calm_slab.chunk));

    let list = DefaultPortals.portals_in(&gen, -600, -600, 600, 600);
    let sink = list
        .iter()
        .find(|p| p.kind == PortalKind::Sinkhole)
        .expect("sinkhole");
    let pos = ChunkPos::new(
        sink.anchor.0.div_euclid(SIZE) as i32,
        (sink.anchor.1 - 2).div_euclid(SIZE) as i32,
        sink.anchor.2.div_euclid(SIZE) as i32,
    );
    let (ox, oy, oz) = (
        i64::from(pos.x) * SIZE,
        i64::from(pos.y) * SIZE,
        i64::from(pos.z) * SIZE,
    );
    let mut slab = Slab::new(pos, gen.palette.stone);
    PortalCarveStage.apply_v2(&sctx, &mut slab);
    for z in oz..oz + SIZE {
        for x in ox..ox + SIZE {
            if DefaultPortals.roof_unlock_y(&gen, x, z).is_none() {
                let surf = gen.height.surface(gen.seed, x, z);
                for y in (surf - 3).max(oy)..=surf.min(oy + SIZE - 1) {
                    assert_eq!(
                        slab.get(x, y, z),
                        Some(gen.palette.stone),
                        "roof breached at ({x},{y},{z})"
                    );
                }
            }
        }
    }
}

#[test]
fn envelope_hints_and_rim_hardening_and_order_determinism() {
    let wg = setup(7);
    let gen = wg.ctx();
    let sink_surf = gen.height.surface(gen.seed, 300, 300);
    let cliff_surf = gen.height.surface(gen.seed, 420, 300);
    let sea_surf = gen.height.surface(gen.seed, 540, 300).max(SEA_LEVEL + 12);
    let sink = PortalSpec {
        kind: PortalKind::Sinkhole,
        anchor: (300, sink_surf, 300),
        dir_q8: (256, 0),
        radius: 10,
        throat_top: sink_surf,
        throat_bottom: 32,
        has_water: false,
        drops_far_height: true,
        province: LandformProvince::KarstTowers,
    };
    let cliff = PortalSpec {
        kind: PortalKind::CliffMouth,
        anchor: (420, cliff_surf, 300),
        dir_q8: (256, 0),
        radius: 5,
        throat_top: cliff_surf,
        throat_bottom: (cliff_surf - 10).max(20),
        has_water: false,
        drops_far_height: false,
        province: LandformProvince::MesaSlot,
    };
    let sea = PortalSpec {
        kind: PortalKind::SeaCave,
        anchor: (540, sea_surf, 300),
        dir_q8: (256, 0),
        radius: 5,
        throat_top: sea_surf,
        throat_bottom: SEA_LEVEL - 6,
        has_water: true,
        drops_far_height: false,
        province: LandformProvince::VolcanicCoast,
    };
    let src = FixedPortals(vec![sink, cliff, sea]);
    let sctx = SurfaceCtx {
        gen: &gen,
        provinces: &mw_worldgen::province::StandardProvinces,
        portals: &src,
        exclusions: &NoExclusion,
    };
    let env_sink = column_envelope_with_portals(&sctx, 300, 300);
    assert_eq!(env_sink.carve_hint, Some(40));
    let env_cliff = column_envelope_with_portals(&sctx, 420, 300);
    assert_eq!(env_cliff.carve_hint, None);
    let mut env_sea = ColumnEnvelope {
        base_top: (sea_surf, gen.palette.stone),
        bridge_span: None,
        carve_hint: None,
        water_tone_override: None,
    };
    apply_portal_envelope(&sctx, 540, 300, &mut env_sea);
    assert_eq!(env_sea.carve_hint, None);
    assert!(env_sea.bridge_span.is_some());

    // Rim hardening: no falling block survives inside the 2..=3 rim ring.
    let pos = ChunkPos::new(
        (300_i64 + 12).div_euclid(SIZE) as i32,
        (sink_surf - 2).div_euclid(SIZE) as i32,
        300_i64.div_euclid(SIZE) as i32,
    );
    let mut slab = Slab::new(pos, gen.palette.sand);
    PortalCarveStage.apply_v2(&sctx, &mut slab);
    let (ox, oy, oz) = slab.origin();
    for z in oz..oz + SIZE {
        for x in ox..ox + SIZE {
            let (dx, dz) = (x - 300, z - 300);
            if dx * dx + dz * dz <= 13 * 13 {
                let surf = gen.height.surface(gen.seed, x, z);
                for y in oy.max(32)..=surf.min(oy + SIZE - 1) {
                    let b = slab.get(x, y, z).unwrap();
                    assert_ne!(b, gen.palette.sand, "unhardened sand at ({x},{y},{z})");
                }
            }
        }
    }

    // Order determinism across shuffled chunk calls.
    let positions = [
        ChunkPos::new(18, 4, 18),
        ChunkPos::new(19, 4, 18),
        ChunkPos::new(26, 4, 18),
    ];
    let run = |order: &[ChunkPos]| -> Vec<u64> {
        order
            .iter()
            .map(|&p| {
                let mut s = Slab::new(p, gen.palette.stone);
                PortalCarveStage.apply_v2(&sctx, &mut s);
                digest(&s.chunk)
            })
            .collect()
    };
    let fwd = run(&positions);
    let mut rev = positions;
    rev.reverse();
    let mut bwd = run(&rev);
    bwd.reverse();
    assert_eq!(fwd, bwd);
}
