//! 在世界坐标下判断近、远景窗口，只有送进渲染器后才换算为局部坐标。
use mw_graphics::grid::{GridRange, SPAN};
use mw_world::Coord;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Coverage {
    Outside,
    Near,
    Far,
}

pub(super) fn in_window(range: GridRange, center: [Coord; 3], key: [Coord; 3]) -> Coverage {
    let inside = |span: [u32; 3]| {
        (0..3).all(|i| {
            let half = Coord::from(span[i] / 2);
            let delta = key[i].saturating_sub(center[i]);
            (-half..half).contains(&delta)
        })
    };
    if inside(range.fine) {
        Coverage::Near
    } else if range.outer != 0 && inside([range.outer; 3]) {
        Coverage::Far
    } else {
        Coverage::Outside
    }
}

/// 原网格不必遍历整个已加载世界，保持原有的枚举顺序。
pub(super) fn standard(center: [Coord; 3]) -> impl Iterator<Item = [Coord; 3]> {
    let axis = move |i: usize| {
        let half = Coord::from(SPAN[i] / 2);
        (-half..half).filter_map(move |d| center[i].checked_add(d))
    };
    axis(0).flat_map(move |x| axis(1).flat_map(move |y| axis(2).map(move |z| [x, y, z])))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;
    const OLD: GridRange = GridRange {
        fine: [16, 8, 16],
        outer: 0,
    };

    #[test]
    fn boundaries_are_half_open_even_far_from_the_origin() {
        let range = GridRange {
            fine: [16; 3],
            outer: 64,
        };
        for x in [6_250_000_000, -6_250_000_000, 0] {
            let classify = |d| in_window(range, [x, -1, -x], [x + d, -1, -x]);
            for d in [-8, 7] {
                assert_eq!(classify(d), Coverage::Near);
            }
            for d in [-32, -9, 8, 31] {
                assert_eq!(classify(d), Coverage::Far);
            }
            for d in [-33, 32] {
                assert_eq!(classify(d), Coverage::Outside);
            }
        }
        assert_eq!(
            in_window(range, [Coord::MAX; 3], [Coord::MIN; 3]),
            Coverage::Outside
        );
    }

    #[test]
    fn the_window_lists_exactly_the_chunks_inside_it() {
        for center in [[3, -1, 40], [6_250_000_000, 0, -6_250_000_000]] {
            let listed: BTreeSet<_> = standard(center).collect();
            assert_eq!(listed.len(), 16 * 8 * 16);
            assert!(listed
                .iter()
                .all(|&key| in_window(OLD, center, key) == Coverage::Near));
        }
    }

    #[test]
    fn chunks_in_the_window_never_share_a_slot() {
        let center = [3, -1, 40];
        let mut slots = BTreeSet::new();
        let mut inside = 0;
        for x in -20..20 {
            for y in -8..8 {
                for z in 20..60 {
                    if in_window(OLD, center, mw_world::coord3([x, y, z])) == Coverage::Near {
                        inside += 1;
                        slots.insert(mw_graphics::grid::slot([x, y, z]));
                    }
                }
            }
        }
        assert_eq!(inside, 16 * 8 * 16);
        assert_eq!(slots.len(), inside);
    }
}
