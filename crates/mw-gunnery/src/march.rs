//! 沿一段线逐格查过去，一格都不跳，所以高速弹不会穿墙。

/// 线段碰到的第一格。
pub(crate) struct Touch {
    /// 在线段上的比例，`[0, 1]`。
    pub t: f64,
    /// 相对锚点的格。
    pub cell: [i32; 3],
    /// 进入面的外法线。
    pub face: [i8; 3],
}

/// 从 `start` 走 `delta`，返回第一个让 `stop` 为真的格。
pub(crate) fn march(
    start: [f64; 3],
    delta: [f64; 3],
    mut stop: impl FnMut([i32; 3]) -> bool,
) -> Option<Touch> {
    let mut cell = start.map(|v| v.floor() as i32);
    if stop(cell) {
        return Some(Touch {
            t: 0.0,
            cell,
            face: [0; 3],
        });
    }
    let mut next = [f64::INFINITY; 3];
    let mut gap = [f64::INFINITY; 3];
    for a in 0..3 {
        if delta[a] > 0.0 {
            next[a] = (f64::from(cell[a]) + 1.0 - start[a]) / delta[a];
            gap[a] = 1.0 / delta[a];
        } else if delta[a] < 0.0 {
            next[a] = (f64::from(cell[a]) - start[a]) / delta[a];
            gap[a] = -1.0 / delta[a];
        }
    }
    loop {
        let mut axis = 0;
        for a in 1..3 {
            if next[a] < next[axis] {
                axis = a;
            }
        }
        let t = next[axis];
        if t.is_nan() || t > 1.0 {
            return None;
        }
        let sign: i8 = if delta[axis] > 0.0 { 1 } else { -1 };
        cell[axis] = cell[axis].saturating_add(i32::from(sign));
        next[axis] += gap[axis];
        if stop(cell) {
            let mut face = [0; 3];
            face[axis] = -sign;
            return Some(Touch { t, cell, face });
        }
    }
}

/// 线段的包围盒是否碰到 `[lo, hi)`。
pub(crate) fn overlaps(a: [f64; 3], b: [f64; 3], (lo, hi): ([i32; 3], [i32; 3])) -> bool {
    (0..3).all(|i| a[i].max(b[i]) >= f64::from(lo[i]) && a[i].min(b[i]) < f64::from(hi[i]))
}
