use mw_hamlet::biome_styles::{
    plan_at_site, plan_hamlet, validate_plan, BiomeStyle, Coord, PlanError, PlotKind, Rect,
    MIN_SLOT_GAP,
};
use mw_hamlet::Site;
use mw_worldgen::biome::Biome;
use mw_worldgen::climate::{ClimateSource, LatticeClimate};
use std::collections::BTreeSet;

struct FixedClimate(Biome);

impl ClimateSource for FixedClimate {
    fn tiers(&self, _seed: i64, _x: i64, _z: i64) -> (usize, usize) {
        (2, 2)
    }

    fn node_spacing(&self) -> i64 {
        384
    }

    fn biome(&self, _seed: i64, _x: i64, _z: i64) -> Biome {
        self.0
    }
}

#[test]
fn all_biomes_map_and_cover_six_styles() {
    let mut covered = BTreeSet::new();
    for biome in Biome::ALL {
        covered.insert(BiomeStyle::from_biome(biome));
    }
    assert_eq!(covered.len(), BiomeStyle::ALL.len());
    for style in BiomeStyle::ALL {
        assert!(covered.contains(&style), "missing style {style:?}");
        assert!(!style.slug().is_empty());
        assert!(!style.name_zh().is_empty());
        let mat = style.materials();
        for key in [
            mat.wall,
            mat.roof,
            mat.floor,
            mat.path,
            mat.fence,
            mat.pillar,
            mat.light,
            mat.crop,
            mat.bell,
            mat.well_rim,
        ] {
            assert!(key.starts_with("base:"), "unexpected block key {key}");
        }
    }
    // 六套风格材质组合互不完全相同。
    let unique_palettes: BTreeSet<_> = BiomeStyle::ALL
        .iter()
        .map(|s| {
            let m = s.materials();
            (m.wall, m.roof, m.floor, m.path, m.crop)
        })
        .collect();
    assert_eq!(unique_palettes.len(), 6);
}

#[test]
fn deterministic_plan_contains_all_kinds_without_overlap() {
    let center: [Coord; 3] = [1_000_000_000_000, 72, -2_500_000_000_000];
    let mut rotations = BTreeSet::new();
    for style in BiomeStyle::ALL {
        for seed in [1_i64, 42, 2026, -9999] {
            let a = plan_hamlet(style, seed, center).expect("valid plan");
            let b = plan_hamlet(style, seed, center).expect("deterministic plan");
            assert_eq!(a, b);
            assert!(a.rotation < 4);
            rotations.insert(a.rotation);
            validate_plan(&a).expect("plan passes validation");

            let kinds: BTreeSet<_> = a.slots.iter().map(|s| s.kind).collect();
            for kind in PlotKind::ALL {
                assert!(kinds.contains(&kind), "missing plot kind {kind:?}");
            }
            for slot in &a.slots {
                assert!(a
                    .outer_bounds
                    .contains(slot.bounds.min_x, slot.bounds.min_z));
                assert!(a
                    .outer_bounds
                    .contains(slot.bounds.max_x, slot.bounds.max_z));
                assert!(slot.bounds.contains(slot.entrance[0], slot.entrance[1]));
                assert_eq!(slot.floor_y, center[1]);
            }
        }
    }
    assert!(rotations.len() >= 2, "rotation should vary across seeds");
}

#[test]
fn plan_at_site_uses_climate_source() {
    let site = Site {
        cell: [0, 0],
        x: 128,
        y: 68,
        z: -64,
    };
    let fixed = FixedClimate(Biome::RedSand);
    let plan = plan_at_site(&site, 77, &fixed).expect("site plan");
    assert_eq!(plan.style, BiomeStyle::Desert);
    assert_eq!(plan.center, [site.x, site.y, site.z]);

    let climate = LatticeClimate::default();
    let expected = BiomeStyle::from_biome(climate.biome(2026, site.x, site.z));
    let actual = plan_at_site(&site, 2026, &climate).expect("lattice site plan");
    assert_eq!(actual.style, expected);
}

#[test]
fn large_64bit_coords_overflow_and_validation_errors() {
    let far: [Coord; 3] = [Coord::MAX - 20, 64, Coord::MIN + 20];
    let far_plan = plan_hamlet(BiomeStyle::Snowfield, 7, far).expect("far valid plan");
    assert!(validate_plan(&far_plan).is_ok());

    let edge: [Coord; 3] = [Coord::MAX - 2, 64, 0];
    assert_eq!(
        plan_hamlet(BiomeStyle::Taiga, 7, edge),
        Err(PlanError::CoordinateOverflow)
    );

    let mut overlapping = far_plan.clone();
    overlapping.slots[1].bounds = overlapping.slots[0].bounds;
    assert_eq!(
        validate_plan(&overlapping),
        Err(PlanError::SlotOverlap(0, 1))
    );

    let mut too_close = plan_hamlet(BiomeStyle::Grassland, 1, [0, 64, 0]).expect("origin plan");
    // 紧贴 0 号槽位右侧，切比雪夫净间隔为 0 < MIN_SLOT_GAP。
    let bell = too_close.slots[0].bounds;
    too_close.slots[1].bounds = Rect {
        min_x: bell.max_x + 1,
        max_x: bell.max_x + 5,
        min_z: bell.min_z,
        max_z: bell.max_z,
    };
    assert_eq!(
        validate_plan(&too_close),
        Err(PlanError::InsufficientGap(0, 1, MIN_SLOT_GAP))
    );
}
