//! 轻量化：用轻蒙皮换掉钢板的载具，电动机按省下的重量少要电。
//!
//! 重量本身已经进了解算（加速、爬升和载重都跟着变），这里只补耗电这一项。

/// 一格钢板的质量，省了多少以它为准。
pub const STEEL_MASS: f32 = 7.8;

/// 再轻也至少要付的耗电比例。
pub const LEAST_DRAW: f32 = 0.5;

/// 电动机耗电占原来的几成。`mass` 是整车现在的质量，`saved` 是轻蒙皮比钢板省下的质量。
#[must_use]
pub fn draw_factor(mass: f32, saved: f32) -> f32 {
    if !(mass > 0.0 && saved > 0.0 && mass.is_finite() && saved.is_finite()) {
        return 1.0;
    }
    (mass / (mass + saved)).max(LEAST_DRAW)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_saved_weight_lowers_the_draw() {
        assert_eq!(draw_factor(100.0, 0.0), 1.0);
        assert!((draw_factor(100.0, 25.0) - 0.8).abs() < 1e-6);
        assert_eq!(draw_factor(1.0, 1000.0), LEAST_DRAW);
        assert_eq!(draw_factor(f32::NAN, 1.0), 1.0);
    }
}
