//! 经典递增历练等级曲线纯函数（单机、服务端与界面共用唯一出处）。
//!
//! 约束：零墙钟、确定性、累积历练与等级换算采用 `u64`/`u128` 饱和整数运算以防溢出。

/// 从指定等级升至下一级所需的历练点数。
///
/// 分段线性递增：
/// - `0..=15`: `2 * level + 7`
/// - `16..=30`: `5 * level - 38`
/// - `31..`: `9 * level - 158`
pub const fn xp_to_next_level(level: u32) -> u64 {
    let l = level as u64;
    if l <= 15 {
        2 * l + 7
    } else if l <= 30 {
        5 * l - 38
    } else {
        9u64.saturating_mul(l).saturating_sub(158)
    }
}

/// 达到指定等级所需的累计总历练点数（超出 `u64::MAX` 时饱和为 `u64::MAX`）。
pub const fn xp_for_level(level: u32) -> u64 {
    let l = level as u128;
    let total: u128 = if l <= 16 {
        l * l + 6 * l
    } else if l <= 31 {
        let n = l - 16;
        352 + (5 * n * n + 79 * n) / 2
    } else {
        let m = l - 31;
        1507 + (9 * m * m + 233 * m) / 2
    };
    if total > u64::MAX as u128 {
        u64::MAX
    } else {
        total as u64
    }
}

/// 由累计总历练点数反查当前等级。
///
/// 对任意 `total_xp < u64::MAX`，返回值满足
/// `xp_for_level(level) <= total_xp < xp_for_level(level + 1)`。
pub fn level_from_xp(total_xp: u64) -> u32 {
    let mut lo: u32 = 0;
    let mut hi: u32 = u32::MAX;
    while lo < hi {
        let mid = lo + (hi - lo).div_ceil(2);
        if xp_for_level(mid) <= total_xp {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    lo
}

/// 返回当前历练点数在所在等级内的进度比例，范围 `[0.0, 1.0]`。
pub fn level_progress_ratio(total_xp: u64) -> f32 {
    let level = level_from_xp(total_xp);
    if level == u32::MAX {
        return 1.0;
    }
    let base = xp_for_level(level);
    let need = xp_to_next_level(level);
    if need == 0 {
        return 1.0;
    }
    let into = total_xp.saturating_sub(base).min(need);
    (into as f64 / need as f64).clamp(0.0, 1.0) as f32
}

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
