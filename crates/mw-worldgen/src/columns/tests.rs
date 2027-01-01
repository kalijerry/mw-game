//! 验证同列复用、换代与气候查询。

use super::*;
use crate::climate::LatticeClimate;
use crate::terrain::LayeredTerrain;

#[test]
fn cached_columns_match_the_sources_near_and_far() {
    let (height, climate) = (LayeredTerrain::default(), LatticeClimate::default());
    let cache = ColumnCache::default();
    for pos in [ChunkPos::new(-1, 0, 2), ChunkPos::new(-1, 5, 2)] {
        let c = Columns::new(7, &height, &climate, &cache, pos);
        for x in -60..40 {
            for z in 0..80 {
                assert_eq!(c.surface(7, x, z), height.surface(7, x, z), "{x} {z}");
                assert_eq!(c.biome(7, x, z), climate.biome(7, x, z), "{x} {z}");
            }
        }
        assert_eq!(c.surface(8, -5, 40), height.surface(8, -5, 40), "别的种子");
    }
    assert_eq!(cache.0.lock().unwrap().now.len(), 9, "上下层共用同一批");
}

#[test]
fn old_columns_are_dropped_but_ones_in_use_survive() {
    let cache = ColumnCache::default();
    let kept = cache.tile((0, 0));
    for i in 1..3 * PER_GENERATION as i64 {
        cache.tile((i, 0));
        if i % 1000 == 0 {
            assert!(Arc::ptr_eq(&kept, &cache.tile((0, 0))));
        }
    }
    let held = cache.0.lock().unwrap();
    assert!(held.now.len() + held.old.len() <= 2 * PER_GENERATION);
}

#[test]
fn province_cache_is_compact_and_matches_source() {
    use crate::province::LayeredProvinces;

    assert_eq!(std::mem::size_of::<LandformProvince>(), 1);
    assert!(std::mem::size_of::<[LandformProvince; AREA]>() * 2 * PER_GENERATION <= 2 << 20);
    let cache = ColumnCache::default();
    let src = LayeredProvinces::default();
    for x in [-640, -17, 0, 120, 720] {
        for z in [-520, -1, 0, 340, 810] {
            assert_eq!(
                cache.province(&src, 42, x, z),
                src.sample(42, x, z).province
            );
        }
    }
}
