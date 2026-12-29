//! 经典递增历练等级曲线纯函数（统一转出 [`mw_items::xp_level`]，保持单一出处）。

pub use mw_items::xp_level::{level_from_xp, level_progress_ratio, xp_for_level, xp_to_next_level};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curve_matches_piecewise_cumulative_sum() {
        let mut acc = 0u64;
        for lv in 0..=100u32 {
            assert_eq!(xp_for_level(lv), acc, "mismatch at level {lv}");
            assert_eq!(level_from_xp(acc), lv, "exact boundary at level {lv}");
            if acc > 0 {
                assert_eq!(level_from_xp(acc - 1), lv - 1, "just below level {lv}");
            }
            acc = acc.saturating_add(xp_to_next_level(lv));
        }
    }

    #[test]
    fn segment_boundaries_are_exact() {
        assert_eq!(xp_to_next_level(0), 7);
        assert_eq!(xp_to_next_level(15), 37);
        assert_eq!(xp_to_next_level(16), 42);
        assert_eq!(xp_to_next_level(30), 112);
        assert_eq!(xp_to_next_level(31), 121);

        assert_eq!(xp_for_level(0), 0);
        assert_eq!(xp_for_level(16), 352);
        assert_eq!(xp_for_level(17), 394);
        assert_eq!(xp_for_level(31), 1507);
        assert_eq!(xp_for_level(32), 1628);
    }

    #[test]
    fn progress_ratio_bounds_and_midpoint() {
        assert_eq!(level_progress_ratio(0), 0.0);
        assert!((level_progress_ratio(3) - (3.0 / 7.0)).abs() < 1e-6);
        assert_eq!(level_progress_ratio(7), 0.0);
        assert!((level_progress_ratio(1628 + 65) - 0.5).abs() < 1e-6);
        assert_eq!(level_progress_ratio(u64::MAX), 1.0);
    }

    #[test]
    fn large_values_do_not_overflow() {
        assert_eq!(xp_for_level(u32::MAX), u64::MAX);
        assert_eq!(xp_for_level(u32::MAX / 2), u64::MAX);
        assert!(xp_to_next_level(u32::MAX) > 0);
        assert_eq!(level_from_xp(u64::MAX), u32::MAX);

        let lv = level_from_xp(1_000_000_000_000);
        assert!(xp_for_level(lv) <= 1_000_000_000_000);
        assert!(xp_for_level(lv + 1) > 1_000_000_000_000);
        let r = level_progress_ratio(1_000_000_000_000);
        assert!((0.0..=1.0).contains(&r));
    }
}
