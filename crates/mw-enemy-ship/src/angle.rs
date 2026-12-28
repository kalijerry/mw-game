//! 毫度角的反三角。和舰炮规则一样只用四则运算，各平台结果一致。

use mw_gunnery::{sin_cos, Angle, DEGREE};

/// 归到 `[-180°, 180°)`。
pub(crate) fn wrap(angle: Angle) -> Angle {
    (angle + 180 * DEGREE).rem_euclid(360 * DEGREE) - 180 * DEGREE
}

/// 向量 `(x, y)` 从 `+x` 起向 `+y` 的角度。零向量给零。
pub(crate) fn atan2(y: f64, x: f64) -> Angle {
    if x == 0.0 && y == 0.0 {
        return 0;
    }
    // 先在第一象限里二分，再按象限翻回去。
    let (ax, ay) = (x.abs(), y.abs());
    let (mut low, mut high) = (0, 90 * DEGREE);
    while low < high {
        let mid = (low + high + 1) / 2;
        let (sin, cos) = sin_cos(mid);
        if ay * cos >= ax * sin {
            low = mid;
        } else {
            high = mid - 1;
        }
    }
    let angle = if x >= 0.0 { low } else { 180 * DEGREE - low };
    if y >= 0.0 {
        angle
    } else {
        -angle
    }
}

/// 水平长度。`hypot` 各平台不保证同样的位，这里只用开方。
pub(crate) fn flat_len(v: [f64; 3]) -> f64 {
    (v[0] * v[0] + v[2] * v[2]).sqrt()
}
