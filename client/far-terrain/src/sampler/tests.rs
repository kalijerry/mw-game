//! `sampler` 的测试：核对远处地表高度、超平坦、树冠与自然小村整平索引。

use super::*;
use mw_worldgen::terrain::{HeightSource, LayeredTerrain};

#[test]
fn columns_follow_the_generator() {
    let far = FarTerrain::new(42, false, 1).unwrap();
    let far_v2 = FarTerrain::new(42, false, 2).unwrap();
    for (x, z) in [(0, 0), (900, -1300), (-2000, 700)] {
        let (y, name) = far.column(x, z);
        let ground = LayeredTerrain::default().surface(42, x, z);
        assert_eq!(y, ground.max(SEA_LEVEL), "{name}");
        assert_eq!(far.column_envelope(x, z), far_v2.column_envelope(x, z));
    }
}

#[test]
fn flat_worlds_stay_flat_far_away() {
    let far = FarTerrain::new(42, true, 1).unwrap();
    for (x, z) in [(0, 0), (900, -1300), (-2000, 700)] {
        assert_eq!(far.column(x, z), (FLAT_SURFACE, "base:grass"));
        assert_eq!(far.canopy(x, z, 4), None);
    }
}

#[test]
fn some_land_cells_carry_a_canopy_above_the_ground() {
    let far = FarTerrain::new(42, false, 1).unwrap();
    let mut found = 0;
    for x in (-800..800).step_by(64) {
        for z in (-800..800).step_by(64) {
            if let Some((top, name)) = far.canopy(x, z, 4) {
                assert!(top > far.column(x + 2, z + 2).0, "{name}");
                assert!(name.contains("leaves"), "{name}");
                found += 1;
            }
        }
    }
    assert!(found > 0);
}

#[test]
fn hamlet_clearings_match_sites_and_suppress_overlap() {
    let far = FarTerrain::new(2026, false, 1).unwrap();
    let r = 3 * mw_hamlet::CELL;
    let sites = mw_hamlet::sites_in(2026, &LayeredTerrain::default(), [-r, -r], [r, r]);
    assert!(!sites.is_empty());
    let clearings = far.hamlet_clearings([-r, -r], [r, r]);
    let s = sites[0];
    assert_eq!(clearings.ground_at(s.x, s.z), Some(s.y));
    assert_eq!(clearings.ground_at(s.x + mw_hamlet::RADIUS + 1, s.z), None);
    assert!(clearings.touches(s.x + mw_hamlet::RADIUS - 1, s.z, 4));
    assert!(!clearings.touches(s.x + mw_hamlet::RADIUS + 2, s.z, 4));
    let flat = FarTerrain::new(2026, true, 1).unwrap();
    assert_eq!(
        flat.hamlet_clearings([-r, -r], [r, r]).ground_at(s.x, s.z),
        None
    );
}
