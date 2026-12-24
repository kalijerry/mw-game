//! 从 `huts` 拆出：`hut_structures_adapt_to_terrain_and_remain_functional`、`waymarkers_allowed_in_spawn_ring_and_chunk_order_is_invariant`。

use super::*;

#[test]
fn hut_structures_adapt_to_terrain_and_remain_functional() {
    let (_reg, bp, _wg) = full_palette();
    let flat_land = FlatHeight(70);
    let water_bed = FlatHeight(SEA_LEVEL - 2);

    let fish = dummy_site(
        HutArchetype::StiltFishery,
        [100, SEA_LEVEL, 100],
        Biome::Riverbank,
    );
    let fm = ops_map(&build_hut_ops(1, &fish, HutArchetype::StiltFishery, &water_bed, &bp).ops);
    assert_eq!(fm.get(&[96, SEA_LEVEL - 3, 95]), Some(&bp.huts.silt));
    assert_eq!(
        fm.get(&[96, SEA_LEVEL - 2, 95]),
        Some(&bp.theme(Biome::Riverbank).pillar)
    );
    assert!(fm.values().any(|&b| b == bp.campfire));
    assert!(fm.values().any(|&b| b == bp.chest));
    assert!(fm.values().any(|&b| b == bp.huts.table));
    assert!(fm.values().any(|&b| b == bp.huts.lantern_hanging));

    let quarry = dummy_site(HutArchetype::QuarryLeanto, [200, 72, 200], Biome::Highland);
    let qm = ops_map(&build_hut_ops(2, &quarry, HutArchetype::QuarryLeanto, &flat_land, &bp).ops);
    assert_eq!(qm.get(&[196, 70, 197]), Some(&bp.cobble));
    assert_eq!(qm.get(&[196, 71, 197]), Some(&bp.cobble));
    assert!(qm.values().any(|&b| b == bp.workbench));
    assert!(qm.values().any(|&b| b == bp.furnace));
    assert!(qm
        .values()
        .any(|&b| b == bp.huts.ore_copper || b == bp.huts.ore_iron || b == bp.huts.ore_coal));

    let canopy = dummy_site(HutArchetype::CanopyWatch, [0, 70, 0], Biome::Redwood);
    let cm = ops_map(&build_hut_ops(3, &canopy, HutArchetype::CanopyWatch, &flat_land, &bp).ops);
    assert_eq!(cm.get(&[-1, 80, 0]), Some(&bp.huts.hatch));
    assert_eq!(cm.get(&[-1, 73, 0]), Some(&bp.air));
    assert_eq!(cm.get(&[-1, 74, 0]), Some(&bp.huts.ladder));
    assert!(cm.values().any(|&b| b == bp.huts.curtain));

    let tundra = dummy_site(HutArchetype::TundraCellar, [0, 70, 0], Biome::Tundra);
    let tm = ops_map(&build_hut_ops(4, &tundra, HutArchetype::TundraCellar, &flat_land, &bp).ops);
    assert_eq!(tm.get(&[0, 68, 0]), Some(&bp.campfire));
    assert_eq!(tm.get(&[0, 68, 4]), Some(&bp.huts.door_lower));
    assert_eq!(tm.get(&[0, 69, 4]), Some(&bp.huts.door_upper));
    for p in [[0, 68, 5], [0, 69, 5], [0, 68, 6], [1, 68, 6], [2, 68, 6]] {
        assert_eq!(tm.get(&p), Some(&bp.air), "L 型隧道 {:?} 必须可通行", p);
    }
    assert!(tm.values().any(|&b| b == bp.huts.frost_moss));

    let wind = dummy_site(
        HutArchetype::WindcatcherCistern,
        [16, 70, 16],
        Biome::RedSand,
    );
    let wm =
        ops_map(&build_hut_ops(5, &wind, HutArchetype::WindcatcherCistern, &flat_land, &bp).ops);
    assert_eq!(wm.get(&[16, 67, 16]), Some(&bp.huts.water));
    assert_eq!(wm.get(&[16, 80, 16]), Some(&bp.air));
    assert_eq!(wm.get(&[17, 80, 17]), Some(&bp.huts.sandstone));
    let mut slab = Slab::new(ChunkPos::new(1, 4, 1), mw_world::AIR);
    slab.set(16, 67, 16, bp.huts.water);
    apply_safety_to_chunk(
        &mut slab,
        &bp,
        wind.bounds,
        false,
        HutArchetype::WindcatcherCistern.allows_water(),
    );
    assert_eq!(
        mw_worldgen::ChunkAccess::get(&slab, 16, 67, 16),
        Some(bp.huts.water)
    );

    let kiln = dummy_site(HutArchetype::CharcoalKiln, [0, 70, 0], Biome::BirchForest);
    let km = ops_map(&build_hut_ops(6, &kiln, HutArchetype::CharcoalKiln, &flat_land, &bp).ops);
    assert!(km
        .values()
        .any(|&b| b == bp.huts.coal_block || b == bp.huts.log));
    assert!(km.values().any(|&b| b == bp.workbench));
    assert!(km.values().any(|&b| b == bp.furnace));
    assert!(km.values().any(|&b| b == bp.huts.casting_bed));
    assert!(km.values().any(|&b| b == bp.campfire));
}

#[test]
fn waymarkers_allowed_in_spawn_ring_and_chunk_order_is_invariant() {
    let height = LayeredTerrain::default();
    let climate = LatticeClimate::default();
    let ex = ExclusionSet::with_spawn_and_overrides(Some([0, 0]), Vec::new());
    let mut found_in_ring = 0usize;
    for cz in -3..=3 {
        for cx in -3..=3 {
            if let Some(m) = waymarker_in_cell(2026, cx, cz, &height, &climate, &ex, &[]) {
                let d2 = dist_sq_i128([0, 0], [m.anchor[0], m.anchor[2]]);
                assert!(d2 > 16 * 16, "微点不应侵入出生核心");
                if d2 < i128::from(KEEP_CLEAR) * i128::from(KEEP_CLEAR) {
                    found_in_ring += 1;
                }
            }
        }
    }
    assert!(found_in_ring > 0, "出生保护圈内应能生成轻量微点");

    let make = || {
        let (_r, bp, mut wg) = full_palette();
        wg.insert_after("specialty", Box::new(SiteStage::new(bp, ex.clone())));
        wg
    };
    let coords: Vec<ChunkPos> = [-18, -1, 0, 12, 24]
        .into_iter()
        .flat_map(|cz| {
            [-20, -2, 0, 11, 22]
                .into_iter()
                .map(move |cx| ChunkPos::new(cx, 4, cz))
        })
        .collect();
    let mut rev = coords.clone();
    rev.reverse();
    let mut shuf = coords.clone();
    shuf.sort_by_key(|p| hash2(2026, 0xBEEF, p.x, p.z));
    let run = |g: &WorldGen, list: &[ChunkPos]| -> BTreeMap<(Coord, Coord, Coord), u64> {
        list.iter()
            .map(|&p| ((p.x, p.y, p.z), digest(&g.chunk(p))))
            .collect()
    };
    let d1 = run(&make(), &coords);
    assert_eq!(d1, run(&make(), &rev));
    assert_eq!(d1, run(&make(), &shuf));
}
