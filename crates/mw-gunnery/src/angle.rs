//! 角度用整数毫度，正余弦只用四则运算，各平台算出同样的位。

/// 角度，单位毫度（千分之一度）。
pub type Angle = i32;

/// 一度是多少毫度。
pub const DEGREE: Angle = 1000;

/// 毫度角的 `(正弦, 余弦)`。
#[must_use]
pub fn sin_cos(angle: Angle) -> (f64, f64) {
    let turn = angle.rem_euclid(360 * DEGREE);
    let quarter = (turn + 45 * DEGREE) / (90 * DEGREE);
    let rest = turn - quarter * 90 * DEGREE;
    let x = f64::from(rest) * (std::f64::consts::PI / 180_000.0);
    let x2 = x * x;
    // |x| <= π/4，泰勒级数截到这里的误差小于 1e-11。
    let s = x
        * (1.0
            - x2 / 6.0
                * (1.0 - x2 / 20.0 * (1.0 - x2 / 42.0 * (1.0 - x2 / 72.0 * (1.0 - x2 / 110.0)))));
    let c = 1.0
        - x2 / 2.0 * (1.0 - x2 / 12.0 * (1.0 - x2 / 30.0 * (1.0 - x2 / 56.0 * (1.0 - x2 / 90.0))));
    match quarter % 4 {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    }
}

/// 方位角和仰角对应的单位方向。方位从 `+x` 起向 `+z` 为正，仰角向 `+y` 为正。
#[must_use]
pub fn direction(yaw: Angle, pitch: Angle) -> [f64; 3] {
    let (ys, yc) = sin_cos(yaw);
    let (ps, pc) = sin_cos(pitch);
    [pc * yc, ps, pc * ys]
}
