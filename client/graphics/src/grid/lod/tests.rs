//! 窗口、物理槽和粗砖位序，不要求有图形设备。
use super::*;
use crate::grid::{cell, summary, CELLS};
use glam::DVec3;
use mw_scene::Coord;

#[test]
fn ranges_have_unique_sizes_and_bounded_allocations() {
    let counts = [2048, 4160, 4352, 33280, 34816, 266240];
    for (level, count) in Level::ALL.into_iter().zip(counts) {
        let range = GridRange::of(level);
        assert_eq!(range.count(), count);
        assert!(range.fine.into_iter().all(u32::is_power_of_two));
        assert!(range.bytes(true, true) <= 128 << 20);
        assert!(range.count() as u64 * SLOT_BYTES <= 9 << 20);
    }
    let old = GridRange::STANDARD;
    assert_eq!(
        old.bytes(true, true),
        SLOTS * CELL_BYTES + bricks::BYTES + reflection_bricks::BYTES
    );
    assert!(Coarse::new(old, old.bytes(true, true)).is_none());
    assert_eq!(GridRange::extra_bytes(Level::Off), 0);
    assert_eq!(
        GridRange::extra_bytes(Level::Cinema),
        92 * (1 << 20) + 320 * 1024
    );
    assert_eq!(GridRange::of(Level::Cinema).near() * CELLS, 256usize.pow(3));
}

#[test]
fn distant_and_fine_slots_match_world_remainders_on_both_sides_of_the_origin() {
    let positions: [Coord; 2] = [-99_999_999_980, 99_999_999_980];
    for x in positions {
        let origin = crate::origin::Origin::default()
            .follow(DVec3::new(x as f64, 0., -x as f64))
            .unwrap();
        for level in Level::ALL.into_iter().skip(1) {
            let r = GridRange::of(level);
            for d in -32..32 {
                let key = [x.div_euclid(16) + d, -3, (-x).div_euclid(16) - d];
                let local = origin.try_chunk(key).unwrap();
                let expected = |span: [u32; 3]| {
                    let [a, b, c] = [0, 1, 2].map(|i| key[i].rem_euclid(span[i].into()) as usize);
                    a + (c + b * span[2] as usize) * span[0] as usize
                };
                assert_eq!(r.index(local), expected(r.fine));
                assert_eq!(r.distant(local), expected([r.outer; 3]));
            }
        }
    }
}

#[test]
fn every_subbrick_and_material_half_survive_the_reduction() {
    let mut cells = [0; CELLS];
    for i in 0..CELLS {
        let (x, z, y) = (i % 16, i / 16 % 16, i / 256);
        cells[i] = cell(42917, 11, 5);
        let (page, mask, light) = coarse::reduce(&cells);
        let bit = x / 4 + z / 4 * 4 + y / 4 * 16;
        let sub = x / 2 % 2 + z / 2 % 2 * 2 + y / 2 % 2 * 4;
        assert_eq!(mask, summary(&cells).1);
        assert_eq!(page[bit / 2], 42917 << (bit % 2 * 16));
        assert_eq!(page[32 + bit / 4], 1 << (bit % 4 * 8 + sub));
        assert_eq!(light, cell(0, 11, 5));
        cells[i] = 0;
    }
}
