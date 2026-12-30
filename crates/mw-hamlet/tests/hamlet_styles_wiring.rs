use mw_hamlet::biome_styles::{
    plan_at_site, plan_hamlet, validate_plan, BiomeStyle, Coord, PlanError, PlotKind, PlotSlot,
    Rect, StyledPlan, MIN_SLOT_GAP,
};
use mw_hamlet::{block_at, in_clearing, landmarks, residents, site_in_cell, Cell, Site};
use mw_worldgen::biome::Biome;
use mw_worldgen::climate::{ClimateSource, LatticeClimate};
use mw_worldgen::terrain::HeightSource;
use std::collections::{BTreeSet, VecDeque};

struct FlatHeight(Coord);
impl HeightSource for FlatHeight {
    fn surface(&self, _seed: i64, _x: Coord, _z: Coord) -> Coord {
        self.0
    }
}

struct FixedClimate(Biome);
impl ClimateSource for FixedClimate {
    fn tiers(&self, _seed: i64, _x: Coord, _z: Coord) -> (usize, usize) {
        (2, 2)
    }
    fn node_spacing(&self) -> Coord {
        384
    }
    fn biome(&self, _seed: i64, _x: Coord, _z: Coord) -> Biome {
        self.0
    }
}

fn find_sample_site(seed: i64) -> Site {
    let flat = FlatHeight(72);
    for cx in -12_i64..=12 {
        for cz in -12_i64..=12 {
            if let Some(site) = site_in_cell(seed, &flat, cx, cz) {
                return site;
            }
        }
    }
    panic!("expected at least one hamlet site for seed {seed}");
}

fn rect_area(r: Rect) -> i128 {
    (i128::from(r.max_x) - i128::from(r.min_x) + 1)
        * (i128::from(r.max_z) - i128::from(r.min_z) + 1)
}

fn is_on_boundary(rect: Rect, pt: [Coord; 2]) -> bool {
    rect.contains(pt[0], pt[1])
        && (pt[0] == rect.min_x
            || pt[0] == rect.max_x
            || pt[1] == rect.min_z
            || pt[1] == rect.max_z)
}

fn assert_tight_outer_bounds(plan: &StyledPlan) {
    let first = plan.slots[0].bounds;
    let tight = plan.slots[1..].iter().fold(first, |acc, s| Rect {
        min_x: acc.min_x.min(s.bounds.min_x),
        max_x: acc.max_x.max(s.bounds.max_x),
        min_z: acc.min_z.min(s.bounds.min_z),
        max_z: acc.max_z.max(s.bounds.max_z),
    });
    assert_eq!(plan.outer_bounds, tight);
}

fn assert_slot_footprints_disjoint_and_spaced(slots: &[PlotSlot]) {
    let min_gap = i128::from(MIN_SLOT_GAP);
    for i in 0..slots.len() {
        for j in (i + 1)..slots.len() {
            let (a, b) = (slots[i].bounds, slots[j].bounds);
            assert!(!a.overlaps(b), "slots {i} and {j} overlap");
            assert!(
                a.chebyshev_gap(b) >= min_gap,
                "slots {i} and {j} gap {} < {min_gap}",
                a.chebyshev_gap(b)
            );
        }
    }
}

fn assert_entrances_connected_by_roads(plan: &StyledPlan) {
    let bell = plan
        .slots
        .iter()
        .find(|s| s.kind == PlotKind::BellPlaza)
        .expect("plan must include BellPlaza");
    let (cx, cz) = (plan.center[0], plan.center[2]);
    let (min_x, max_x) = (
        plan.outer_bounds.min_x - cx - 1,
        plan.outer_bounds.max_x - cx + 1,
    );
    let (min_z, max_z) = (
        plan.outer_bounds.min_z - cz - 1,
        plan.outer_bounds.max_z - cz + 1,
    );
    let entrances: BTreeSet<(Coord, Coord)> = plan
        .slots
        .iter()
        .map(|s| (s.entrance[0] - cx, s.entrance[1] - cz))
        .collect();
    let is_walkable = |dx: Coord, dz: Coord| -> bool {
        if dx < min_x || dx > max_x || dz < min_z || dz > max_z {
            return false;
        }
        entrances.contains(&(dx, dz))
            || !plan
                .slots
                .iter()
                .any(|s| s.bounds.contains(cx + dx, cz + dz))
    };

    let start = (bell.entrance[0] - cx, bell.entrance[1] - cz);
    let mut visited = BTreeSet::from([start]);
    let mut queue = VecDeque::from([start]);
    while let Some((x, z)) = queue.pop_front() {
        for (nx, nz) in [(x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)] {
            if is_walkable(nx, nz) && visited.insert((nx, nz)) {
                queue.push_back((nx, nz));
            }
        }
    }
    for slot in &plan.slots {
        assert!(is_on_boundary(slot.bounds, slot.entrance));
        let key = (slot.entrance[0] - cx, slot.entrance[1] - cz);
        assert!(
            visited.contains(&key),
            "{:?} entrance unreachable in {:?}",
            slot.kind,
            plan.style
        );
    }
}

fn assert_layout_residents_reach_well(site: &Site) {
    let walkable = |x: Coord, z: Coord| -> bool {
        in_clearing(site, x, z)
            && block_at(site, x, site.y, z) == Some(Cell::Grass)
            && block_at(site, x, site.y + 1, z) == Some(Cell::Air)
            && block_at(site, x, site.y + 2, z) == Some(Cell::Air)
    };
    let start = (site.x + 2, site.z);
    assert!(walkable(start.0, start.1), "wellside tile must be walkable");
    let mut visited = BTreeSet::from([start]);
    let mut queue = VecDeque::from([start]);
    while let Some((x, z)) = queue.pop_front() {
        for (nx, nz) in [(x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)] {
            if walkable(nx, nz) && visited.insert((nx, nz)) {
                queue.push_back((nx, nz));
            }
        }
    }
    for [rx, ry, rz] in residents(site) {
        assert_eq!(ry, site.y + 1);
        assert!(in_clearing(site, rx, rz));
        assert!(visited.contains(&(rx, rz)), "resident ({rx}, {rz}) blocked");
    }
}

#[test]
fn six_styles_wire_to_site_layout_and_road_reachability() {
    let style_biomes = [
        (Biome::Meadow, BiomeStyle::Grassland),
        (Biome::RedSand, BiomeStyle::Desert),
        (Biome::Scrub, BiomeStyle::Savanna),
        (Biome::Taiga, BiomeStyle::Taiga),
        (Biome::SnowRidge, BiomeStyle::Snowfield),
        (Biome::GoldenWood, BiomeStyle::AutumnGrove),
    ];
    let site = find_sample_site(2026);
    let site_residents = residents(&site);
    let site_landmarks = landmarks(&site);
    assert_layout_residents_reach_well(&site);

    let mut slugs = BTreeSet::new();
    let mut names = BTreeSet::new();
    type SlotGeometry = (PlotKind, Rect, [Coord; 2], u8);
    let mut baseline_geometry: Option<Vec<SlotGeometry>> = None;

    for (biome, expected_style) in style_biomes {
        let plan = plan_at_site(&site, 2026, &FixedClimate(biome)).expect("styled site plan");
        assert_eq!(plan.style, expected_style);
        assert_eq!(plan.center, [site.x, site.y, site.z]);
        assert!(slugs.insert(plan.style.slug()));
        assert!(names.insert(plan.style.name_zh()));

        validate_plan(&plan).expect("valid plan");
        assert_tight_outer_bounds(&plan);
        assert_slot_footprints_disjoint_and_spaced(&plan.slots);
        assert_entrances_connected_by_roads(&plan);

        let bell = plan
            .slots
            .iter()
            .find(|s| s.kind == PlotKind::BellPlaza)
            .expect("BellPlaza present");
        for ([lx, ly, lz], cell) in site_landmarks {
            assert_eq!(block_at(&site, lx, ly, lz), Some(cell));
            assert!(bell.bounds.contains(lx, lz));
        }
        let total_beds: usize = plan.slots.iter().map(|s| usize::from(s.beds)).sum();
        assert!(total_beds >= site_residents.len());

        let geometry: Vec<_> = plan
            .slots
            .iter()
            .map(|s| (s.kind, s.bounds, s.entrance, s.beds))
            .collect();
        match &baseline_geometry {
            None => baseline_geometry = Some(geometry),
            Some(expected) => assert_eq!(&geometry, expected),
        }
    }
    assert_eq!(slugs.len(), 6);
    assert_eq!(names.len(), 6);
}

#[test]
fn large_and_negative_coord_translation_is_exact_across_seeds() {
    let anchors: [[Coord; 3]; 5] = [
        [0, 64, 0],
        [-1_000_000_000_000, 70, -2_000_000_000_000],
        [4_500_000_000_000, -16, -3_200_000_000_000],
        [Coord::MAX - 32, 96, Coord::MIN + 32],
        [Coord::MIN + 32, 80, Coord::MAX - 32],
    ];
    let seeds = [0_i64, 1, 7, 42, -2026, 999_999];
    let mut seen_rotations = BTreeSet::new();

    for center in anchors {
        for seed in seeds {
            let origin_plan =
                plan_hamlet(BiomeStyle::Grassland, seed, [0, center[1], 0]).expect("origin plan");
            let far_plan = plan_hamlet(BiomeStyle::AutumnGrove, seed, center).expect("far plan");
            let replay = plan_hamlet(BiomeStyle::AutumnGrove, seed, center).expect("replay plan");
            assert_eq!(far_plan, replay);
            seen_rotations.insert(far_plan.rotation);

            validate_plan(&far_plan).expect("far plan valid");
            assert_tight_outer_bounds(&far_plan);
            assert_slot_footprints_disjoint_and_spaced(&far_plan.slots);
            assert_entrances_connected_by_roads(&far_plan);

            // 确认大坐标/负坐标下各槽位面积与类型保持不变（允许因中心哈希旋转 90°）。
            for (orig, far) in origin_plan.slots.iter().zip(far_plan.slots.iter()) {
                assert_eq!(orig.kind, far.kind);
                assert_eq!(far.floor_y, center[1]);
                assert!(far.bounds.is_valid());
                assert!(far.bounds.contains(far.entrance[0], far.entrance[1]));
                assert_eq!(rect_area(orig.bounds), rect_area(far.bounds));
            }
        }
    }
    assert!(seen_rotations.len() >= 3);
}

#[test]
fn climate_sampling_and_validation_reject_invalid_plans() {
    let climate = LatticeClimate::default();
    let site = find_sample_site(77);
    let plan = plan_at_site(&site, 77, &climate).expect("lattice site plan");
    assert_eq!(
        plan.style,
        BiomeStyle::from_biome(climate.biome(77, site.x, site.z))
    );
    assert_entrances_connected_by_roads(&plan);

    let mut empty = plan.clone();
    empty.slots.clear();
    assert_eq!(validate_plan(&empty), Err(PlanError::EmptyPlan));

    let mut no_bell = plan.clone();
    no_bell.slots.retain(|s| s.kind != PlotKind::BellPlaza);
    assert_eq!(validate_plan(&no_bell), Err(PlanError::MissingBellPlaza));

    let mut inverted = plan.clone();
    inverted.slots[0].bounds = Rect {
        min_x: 10,
        max_x: 5,
        min_z: 0,
        max_z: 2,
    };
    assert_eq!(
        validate_plan(&inverted),
        Err(PlanError::InvalidBounds(inverted.slots[0].index))
    );

    assert_eq!(
        plan_hamlet(BiomeStyle::Desert, 1, [Coord::MIN + 1, 64, 0]),
        Err(PlanError::CoordinateOverflow)
    );
}
